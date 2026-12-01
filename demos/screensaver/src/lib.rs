//! The pure core of a character screensaver: a seed, parameters and a time give a frame, a grid of cells
//! each holding one character (or nothing) and one grey level. The entry is not in the frame: it is one map of
//! arrival times at its own grain in device pixels (`Entry`), from which a window shades each grain by its clock.
//! No window, no OS code, no dependency outside the kit.
//!
//! Determinism: the same seed, parameters, grid and time give the same frame, on the same build and
//! platform; across platforms `sin` and `exp` may differ in the last bit.
//!
//! Costs, measured by `tests/frame_time.rs` in release on 2026-12-01 (a home server, the gnu toolchain), for a
//! 3840 x 2160 display: the scene's 160 x 90 grid at 24 px cells takes about 40 µs a frame. The entry takes about
//! 130 ms once to prepare at its default grain of 2 px (each of the 2 million grains' organic way and arrival)
//! and 530 ms at 1 px (8.3 million grains); shading every grain on the CPU (`Entry::paint`, a table read per
//! grain) costs about 30 ms a frame at 2 px and 120 ms at 1 px, too slow for a window, which shades on the GPU
//! instead: either from the arrival map uploaded once, or from a few numbers per seed (and the circuit's coarse
//! map) with the arrival computed in the shader, as the preview's page does.

pub mod blue;
pub mod curve;
pub mod entry;
pub mod frame;
pub mod params;
pub mod rand;
pub mod scene;
pub mod variants;

pub use curve::Curve;
pub use entry::{Entry, Grain, Look, Pace, Place, STARTS_MAX, Shade, Side, Spread, Start, Style};
pub use frame::{Cell, EMPTY, Frame};
pub use params::Params;

use rand::smoothstep;
use scene::Scene;

pub struct Saver {
    entry: Entry,
    scene: Scene,
    p: Params,
    cols: u16,
    rows: u16,
}

impl Saver {
    /// `width` and `height` are the display's size in device pixels: the entry lives on them, the scene on the grid of cells.
    pub fn new(seed: u64, p: &Params, width: u32, height: u32) -> Saver {
        let (cols, rows) = Saver::grid_for(p, width, height);
        Saver { entry: Entry::new(seed, p, width, height), scene: Scene::new(seed, p, cols, rows), p: p.clone(), cols, rows }
    }

    /// The grid that covers a display of `width` x `height` pixels at `p.cell_px` (floor of each).
    pub fn grid_for(p: &Params, width: u32, height: u32) -> (u16, u16) {
        ((width as f32 / p.cell_px).floor() as u16, (height as f32 / p.cell_px).floor() as u16)
    }

    /// Columns and rows of the frame.
    pub fn grid(&self) -> (u16, u16) {
        (self.cols, self.rows)
    }

    pub fn entry(&self) -> &Entry {
        &self.entry
    }

    /// When the entry is over and every grain is black: the scene starts here. It changes with the seed.
    pub fn entry_end(&self) -> f64 {
        self.entry.end()
    }

    pub fn frame(&self, t: f64) -> Frame {
        let mut f = Frame::new(self.cols, self.rows);
        self.frame_into(t, &mut f);
        f
    }

    /// Reuses `out`, resizing it if the grid differs. Negative `t` behaves as 0.
    pub fn frame_into(&self, t: f64, out: &mut Frame) {
        if out.cols != self.cols || out.rows != self.rows {
            *out = Frame::new(self.cols, self.rows);
        }
        out.cells.fill(EMPTY);
        let t = t.max(0.0);
        let end = self.entry_end();
        if t >= end {
            let ts = t - end;
            self.scene.draw(ts, smoothstep(0.0, self.p.handover_seconds, ts as f32), out);
        }
    }
}
