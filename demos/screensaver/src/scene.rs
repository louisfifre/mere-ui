//! The scene: thin flows seen in perspective, drawn as the direction of the line through each cell.

use crate::frame::Frame;
use crate::params::Params;
use crate::rand::{hash, range, smoothstep};
use mere_math::{Mat4, Vec3};
use std::f32::consts::TAU;

/// The characters a trail's head is written with when `code_share` is above 0.
pub const CODE_GLYPHS: &str = "0123456789abcdef{}<>=;";

pub struct Scene {
    seed: u64,
    p: Params,
    cols: u16,
    rows: u16,
    vp: Mat4,
}

impl Scene {
    pub fn new(seed: u64, p: &Params, cols: u16, rows: u16) -> Scene {
        // The camera never moves: the maintainer dislikes camera effects, so depth shows only by
        // perspective and by dimming. Cells are square, so the aspect is cols/rows.
        let proj = Mat4::perspective_reversed(p.fov_degrees.to_radians(), cols as f32 / rows as f32, 0.1);
        let view = Mat4::look_at(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, -1.0), Vec3::new(0.0, 1.0, 0.0));
        Scene { seed, p: p.clone(), cols, rows, vp: proj * view }
    }

    /// Screen position in cells, or None behind the near limit.
    fn project(&self, q: Vec3) -> Option<(f32, f32)> {
        let c = self.vp.transform(q);
        if c[3] <= 0.1 {
            return None;
        }
        Some(((c[0] / c[3] + 1.0) / 2.0 * self.cols as f32, (1.0 - c[1] / c[3]) / 2.0 * self.rows as f32))
    }

    /// Draws the flows at scene time `ts` (seconds since the scene began), every intensity scaled by `fade` (0..1).
    pub fn draw(&self, ts: f64, fade: f32, out: &mut Frame) {
        for i in 0..self.p.flow_count as u64 {
            self.draw_slot(i, ts.max(0.0), fade, out);
        }
    }

    fn draw_slot(&self, i: u64, ts: f64, fade: f32, out: &mut Frame) {
        let p = &self.p;
        // Members of a shoal draw from their shoal's hash, so they share timing and way and read as one current.
        let shoal = i / p.flow_group_size.max(1) as u64;
        let m = i % p.flow_group_size.max(1) as u64;
        let hs = hash(self.seed ^ 0xF10, shoal);
        let period = range(hash(hs, 1), p.flow_period_min, p.flow_period_max);
        let offset = range(hash(hs, 2), 0.0, period);
        let u = ts + offset as f64;
        let g = (u / period as f64).floor();
        let s = (u - g * period as f64) as f32;
        // ts and offset are never negative, so the generation g is a plain count.
        let hg = hash(hs, 1000 + g as u64);
        let life = period * range(hash(hg, 1), p.flow_life_share_min, p.flow_life_share_max);
        let lag = if m == 0 { 0.0 } else { range(hash(hg, 200 + m), 0.0, p.group_lag_seconds) };
        let s = s - lag;
        if s < 0.0 || s > life {
            return; // a lagging member is born later than its leader
        }

        let depth = range(hash(hg, 2), p.depth_near, p.depth_far);
        let hh = depth * (p.fov_degrees.to_radians() / 2.0).tan();
        let hw = hh * self.cols as f32 / self.rows as f32;
        let mut centre = Vec3::new(range(hash(hg, 3), -0.9, 0.9) * hw, range(hash(hg, 4), -0.9, 0.9) * hh, -depth);
        if m != 0 {
            let at = |axis: u64| range(hash(hg, 300 + 3 * m + axis), -1.0, 1.0) * p.group_spread;
            centre = centre + Vec3::new(at(0), at(1), at(2));
        }
        let r = Vec3::new(range(hash(hg, 5), -1.0, 1.0), range(hash(hg, 6), -1.0, 1.0), range(hash(hg, 7), -1.0, 1.0));
        let way = (Vec3::new(p.drift_x, p.drift_y, p.drift_z) + r * p.drift_spread).normalized();
        // Three waves, each with its own frequency, per-axis phases and amplitude.
        let mut waves = [(0.0f32, [0.0f32; 3], 0.0f32); 3];
        for (n, w) in waves.iter_mut().enumerate() {
            let k = n as u64 + 1;
            w.0 = p.wiggle_freq * k as f32 * range(hash(hg, 10 + k), 0.7, 1.3);
            for axis in 0..3 {
                w.1[axis] = range(hash(hg, 20 + 3 * k + axis as u64), 0.0, TAU);
            }
            w.2 = p.wiggle_amp / k as f32;
        }
        // Analytic in time, so the frame stays a pure function of time: no state to step.
        // At mid-life the flow crosses its centre, which is inside the view.
        let pos = |t: f32| {
            let mut q = centre + way * (p.flow_speed * (t - life / 2.0));
            for (f, ph, a) in &waves {
                q = q + Vec3::new(a * (f * t + ph[0]).sin(), a * (f * t + ph[1]).sin(), a * (f * t + ph[2]).sin());
            }
            q
        };

        let n = p.trail_samples.max(1) as usize;
        let head_env = smoothstep(0.0, p.flow_fade_seconds, life - s);
        let mut prev: Option<(f32, f32, f32)> = None; // screen x, y and intensity of the point before
        for j in 0..=n {
            let sj = s - j as f32 * p.trail_seconds / n as f32;
            if sj < 0.0 {
                break; // a newborn flow's trail grows from its birth
            }
            let q = pos(sj);
            let env = smoothstep(0.0, p.flow_fade_seconds, sj) * head_env;
            let tail = (1.0 - j as f32 / n as f32).powf(1.5);
            let depth_f = (1.0 - p.depth_dim * (-q.z - p.depth_near) / (p.depth_far - p.depth_near)).clamp(0.0, 1.0);
            let intensity = fade * env * tail * depth_f;
            let cur = self.project(q).map(|(x, y)| (x, y, intensity));
            if let (Some(a), Some(b)) = (prev, cur) {
                self.segment(a, (b.0, b.1), (j, n, hg), out);
            }
            prev = cur;
        }
    }

    /// One segment from `a` (with its intensity) to `b`, in cells. `trail` is the segment's sample index,
    /// the trail's sample count and the flow's generation hash.
    fn segment(&self, a: (f32, f32, f32), b: (f32, f32), trail: (usize, usize, u64), out: &mut Frame) {
        let (j, n, hg) = trail;
        let p = &self.p;
        let intensity = a.2;
        let grey = (intensity * p.grey_max).round();
        if grey < p.grey_min {
            return;
        }
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len = (dx * dx + dy * dy).sqrt();
        let code = (j as f32) < p.code_share * n as f32;
        let glyph = if len < p.depth_glyph_cells {
            '·'
        } else if intensity < p.faint_share {
            '.'
        } else {
            // A cell shows the direction of the line through it, as on the maintainer's website,
            // never a density ramp.
            let deg = (-dy).atan2(dx).to_degrees().rem_euclid(180.0);
            if !(22.5..157.5).contains(&deg) {
                '-'
            } else if deg < 67.5 {
                '/'
            } else if deg < 112.5 {
                '|'
            } else {
                '\\'
            }
        };
        let grey = grey as u8;
        // One step per cell along the longer axis: a line one cell thick, never a staircase two cells wide.
        let steps = (dx.abs().max(dy.abs()).ceil() as usize).max(1);
        for k in 0..=steps {
            let f = k as f32 / steps as f32;
            let (x, y) = ((a.0 + dx * f).floor(), (a.1 + dy * f).floor());
            if x < 0.0 || y < 0.0 || x >= self.cols as f32 || y >= self.rows as f32 {
                continue;
            }
            let index = y as usize * self.cols as usize + x as usize;
            let cell = &mut out.cells[index];
            // The brightest mark wins where flows cross.
            if cell.grey < grey {
                cell.glyph = if code && glyph != '·' && glyph != '.' {
                    // Hashed on the cell, so a character stays still while a trail passes over it instead of flickering.
                    let at = hash(hg, index as u64) as usize % CODE_GLYPHS.len();
                    CODE_GLYPHS.as_bytes()[at] as char
                } else {
                    glyph
                };
                cell.grey = grey;
            }
        }
    }
}
