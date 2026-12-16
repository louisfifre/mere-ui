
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
    pub fn new(seed: u64, p: &Params, width: u32, height: u32) -> Saver {
        let (cols, rows) = Saver::grid_for(p, width, height);
        Saver { entry: Entry::new(seed, p, width, height), scene: Scene::new(seed, p, cols, rows), p: p.clone(), cols, rows }
    }

    pub fn grid_for(p: &Params, width: u32, height: u32) -> (u16, u16) {
        ((width as f32 / p.cell_px).floor() as u16, (height as f32 / p.cell_px).floor() as u16)
    }

    pub fn grid(&self) -> (u16, u16) {
        (self.cols, self.rows)
    }

    pub fn entry(&self) -> &Entry {
        &self.entry
    }

    pub fn entry_end(&self) -> f64 {
        self.entry.end()
    }

    pub fn frame(&self, t: f64) -> Frame {
        let mut f = Frame::new(self.cols, self.rows);
        self.frame_into(t, &mut f);
        f
    }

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
