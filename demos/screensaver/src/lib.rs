//! The pure core of a character screensaver: a seed, parameters and a time give a frame, a grid of cells
//! each holding one character (or nothing), one grey level, and whether the entry has covered it yet.
//! No window, no OS code, no dependency outside the kit.
//!
//! Determinism: the same seed, parameters, grid and time give the same frame, on the same build and
//! platform; across platforms `sin` and `exp` may differ in the last bit.
//!
//! Frame time, measured by `tests/frame_time.rs` in release on 2026-12-01 (a home server, the gnu toolchain), for the 160 x 90 grid
//! of a 3840 x 2160 display at 24 px cells: about 140 µs a frame in the scene (226 µs at most), 22 µs during
//! the entry, and 2.3 ms once for `Saver::new`, which runs the entry's shortest paths. Cheap enough that the
//! window's cost will be drawing the glyphs, not computing them.

pub mod entry;
pub mod frame;
pub mod params;
pub mod rand;
pub mod scene;

pub use entry::Side;
pub use frame::{Cell, EMPTY, Frame};
pub use params::Params;

use entry::Entry;
use rand::{hash, smoothstep};
use scene::Scene;

pub struct Saver {
    // Kept for the front's glyphs, which are hashed per cell.
    seed: u64,
    entry: Entry,
    scene: Scene,
    p: Params,
    cols: u16,
    rows: u16,
}

/// The marks a freshly reached cell shows: faint, so the front reads as grain, not as a line.
const FRONT_GLYPHS: [char; 4] = ['.', '·', '\'', ','];

impl Saver {
    pub fn new(seed: u64, p: &Params, cols: u16, rows: u16) -> Saver {
        Saver { seed, entry: Entry::new(seed, p, cols, rows), scene: Scene::new(seed, p, cols, rows), p: p.clone(), cols, rows }
    }

    /// The grid that covers a display of `width` x `height` pixels at `p.cell_px` (floor of each).
    pub fn grid_for(p: &Params, width: u32, height: u32) -> (u16, u16) {
        ((width as f32 / p.cell_px).floor() as u16, (height as f32 / p.cell_px).floor() as u16)
    }

    pub fn side(&self) -> Side {
        self.entry.side
    }

    /// When the entry is over and every cell is black: entry_seconds + front_seconds. The scene starts here.
    pub fn entry_end(&self) -> f64 {
        (self.p.entry_seconds + self.p.front_seconds) as f64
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
        let t = t.max(0.0);
        let end = self.entry_end();
        if t < end {
            for (i, cell) in out.cells.iter_mut().enumerate() {
                let since = t - self.entry.arrival(i) as f64;
                *cell = if since < 0.0 {
                    EMPTY
                } else if since < self.p.front_seconds as f64 {
                    let glyph = FRONT_GLYPHS[(hash(self.seed ^ 0xF0, i as u64) % 4) as usize];
                    Cell { glyph, grey: self.p.front_grey.round() as u8, cover: true }
                } else {
                    Cell { glyph: ' ', grey: 0, cover: true }
                };
            }
        } else {
            out.cells.fill(Cell { glyph: ' ', grey: 0, cover: true });
            let ts = t - end;
            self.scene.draw(ts, smoothstep(0.0, self.p.handover_seconds, ts as f32), out);
        }
    }
}
