//! The saver as an application of the kit: the core's entry drawn by the dissolve shader over whatever is
//! under the window, then the core's scene as glyphs on black.

use mere_app::{App, Event, Gfx, WindowRequest};
use mere_draw::{Cmd, Dissolve, DrawList, ImageId, TimesId, Weight};
use mere_math::{Color, Rect, Vec2};
use screensaver::{Frame, Params, Saver};
use std::time::Instant;

pub enum Clock {
    /// Seconds count from the first frame, which sets the instant.
    Live(Option<Instant>),
    Fixed(f64),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Desktop {
    Light,
    Dark,
}

/// Frames and intervals of one phase, to read the frame rate on a real card.
#[derive(Default)]
struct Intervals {
    frames: u32,
    sum: f64,
    worst: f64,
}

impl Intervals {
    fn add(&mut self, seconds: f64) {
        self.frames += 1;
        self.sum += seconds;
        self.worst = self.worst.max(seconds);
    }

    fn text(&self, name: &str) -> String {
        let mean = if self.frames > 0 { self.sum / self.frames as f64 } else { 0.0 };
        format!("{name}: {} intervals, mean {:.2} ms, worst {:.2} ms", self.frames, mean * 1e3, self.worst * 1e3)
    }
}

pub struct SaverApp {
    seed: u64,
    params: Params,
    clock: Clock,
    desktop: Option<Desktop>,
    close_after: Option<f64>,
    saver: Option<Saver>,
    size: (u32, u32),
    scale: f32,
    frame: Frame,
    list: DrawList,
    last: Option<(Instant, bool)>,
    entry_times: Intervals,
    scene_times: Intervals,
    now: f64,
}

impl SaverApp {
    /// `desktop`: a stand-in desktop drawn under the entry, for offscreen pictures; None in the window, where the live desktop shows through.
    pub fn new(seed: u64, params: Params, clock: Clock, desktop: Option<Desktop>) -> SaverApp {
        SaverApp {
            seed,
            params,
            clock,
            desktop,
            close_after: None,
            saver: None,
            size: (0, 0),
            scale: 1.0,
            frame: Frame::new(0, 0),
            list: DrawList::default(),
            last: None,
            entry_times: Intervals::default(),
            scene_times: Intervals::default(),
            now: 0.0,
        }
    }

    /// The window closes by itself this many seconds after its first frame.
    pub fn with_close_after(mut self, seconds: f64) -> SaverApp {
        self.close_after = Some(seconds);
        self
    }

    /// The core, once `start` has run.
    pub fn saver(&self) -> Option<&Saver> {
        self.saver.as_ref()
    }

    /// Moves a fixed clock, so a test can draw many frames without preparing the core again.
    pub fn set_fixed(&mut self, seconds: f64) {
        self.clock = Clock::Fixed(seconds);
    }

    /// The intervals between frames, the entry's and the scene's apart.
    pub fn timing(&self) -> String {
        format!("{}; {}", self.entry_times.text("entry"), self.scene_times.text("scene"))
    }

    fn seconds(&mut self) -> f64 {
        match &mut self.clock {
            Clock::Fixed(t) => *t,
            Clock::Live(start) => start.get_or_insert_with(Instant::now).elapsed().as_secs_f64(),
        }
    }
}

impl App for SaverApp {
    fn start(&mut self, gfx: &mut dyn Gfx) {
        let (w, h) = gfx.size_px();
        self.size = (w, h);
        self.scale = gfx.scale();
        let saver = Saver::new(self.seed, &self.params, w, h);
        let entry = saver.entry();
        gfx.upload_times(TimesId(0), entry.cols, entry.rows, entry.arrivals());
        if let Some(d) = self.desktop {
            gfx.upload_image(ImageId(0), w, h, &stand_in(d, w, h));
        }
        self.saver = Some(saver);
    }

    fn event(&mut self, event: Event) -> bool {
        if let Event::Resized { scale, .. } = event {
            self.scale = scale;
        }
        true
    }

    fn frame(&mut self, gfx: &mut dyn Gfx, _: f32) -> bool {
        let t = self.seconds();
        self.now = t;
        let Some(saver) = &self.saver else { return false };
        let (w, h) = self.size;
        let scale = self.scale;
        let in_entry = t < saver.entry_end();
        let at = Instant::now();
        if let Some((before, was_entry)) = self.last {
            // The gap belongs to the phase the previous frame was in.
            let gap = at.duration_since(before).as_secs_f64();
            if was_entry { self.entry_times.add(gap) } else { self.scene_times.add(gap) }
        }
        self.last = Some((at, in_entry));
        self.list.cmds.clear();
        if in_entry {
            gfx.begin(Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 });
            if self.desktop.is_some() {
                self.list.image(ImageId(0), Rect::new(0.0, 0.0, w as f32 / scale, h as f32 / scale));
                gfx.draw_list(&self.list);
            }
            let entry = saver.entry();
            let look = &entry.look;
            gfx.draw_dissolve(&Dissolve {
                times: TimesId(0),
                square_px: entry.grain,
                now: t as f32,
                steps: look.steps() as u32,
                seconds: look.ramp,
                bend: look.bend,
                reach: look.reach,
                veil: look.veil,
                passage_grey: look.passage_grey,
            });
        } else {
            gfx.begin(Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 });
            saver.frame_into(t, &mut self.frame);
            let (cell, glyph) = (self.params.cell_px, self.params.glyph_px);
            let f = &self.frame;
            for row in 0..f.rows {
                for col in 0..f.cols {
                    let c = f.at(col, row);
                    if c.glyph == ' ' {
                        continue;
                    }
                    // 0.6 em is IBM Plex Mono's advance and 1.3 em its line box: an approximation, the scene is not final.
                    let x = (col as f32 * cell + (cell - 0.6 * glyph) / 2.0) / scale;
                    let y = (row as f32 * cell + (cell - 1.3 * glyph) / 2.0) / scale;
                    let g = c.grey as f32 / 255.0;
                    self.list.cmds.push(Cmd::Text {
                        at: Vec2::new(x, y),
                        text: c.glyph.to_string(),
                        size: glyph / scale,
                        color: Color { r: g, g, b: g, a: 1.0 },
                        weight: Weight::default(),
                    });
                }
            }
            gfx.draw_list(&self.list);
        }
        gfx.end();
        true
    }

    fn take_request(&mut self) -> Option<WindowRequest> {
        let after = self.close_after?;
        if self.now >= after {
            self.close_after = None;
            return Some(WindowRequest::Close);
        }
        None
    }
}

/// A stand-in desktop of `width` x `height` pixels, RGBA rows, opaque.
pub fn stand_in(desktop: Desktop, width: u32, height: u32) -> Vec<u8> {
    let (stops, window, border, band): ([u32; 3], u32, u32, u32) = match desktop {
        Desktop::Light => ([0x6f86a3, 0x9aa3ad, 0xc9b896], 0xe9e9ea, 0x8a8f96, 0xd3d6da),
        Desktop::Dark => ([0x232a37, 0x1c1e24, 0x2a2520], 0x202020, 0x3a3a3a, 0x2b2b2b),
    };
    let channel = |c: u32, k: usize| ((c >> (16 - 8 * k)) & 255) as f32;
    let mut rgba = vec![255u8; width as usize * height as usize * 4];
    for y in 0..height {
        for x in 0..width {
            let t = (x as f32 / width as f32 + y as f32 / height as f32) / 2.0;
            let (a, b, u) = if t < 0.45 { (stops[0], stops[1], t / 0.45) } else { (stops[1], stops[2], (t - 0.45) / 0.55) };
            let i = (y * width + x) as usize * 4;
            for k in 0..3 {
                rgba[i + k] = (channel(a, k) + (channel(b, k) - channel(a, k)) * u).round() as u8;
            }
        }
    }
    let mut paint = |x0: u32, y0: u32, x1: u32, y1: u32, rgb: u32| {
        for y in y0..y1.min(height) {
            for x in x0..x1.min(width) {
                let i = (y * width + x) as usize * 4;
                for k in 0..3 {
                    rgba[i + k] = channel(rgb, k) as u8;
                }
            }
        }
    };
    for (sx, sy, sw, sh) in [(0.08, 0.10, 0.42, 0.50), (0.55, 0.18, 0.35, 0.40), (0.20, 0.62, 0.50, 0.30)] {
        let (fw, fh) = (width as f32, height as f32);
        let (x0, y0) = ((sx * fw).round() as u32, (sy * fh).round() as u32);
        let (x1, y1) = (((sx + sw) * fw).round() as u32, ((sy + sh) * fh).round() as u32);
        paint(x0, y0, x1, y1, border);
        let band_end = y0 + ((y1 - y0) as f32 * 0.08).round() as u32;
        paint(x0 + 1, y0 + 1, x1.saturating_sub(1), y1.saturating_sub(1), window);
        paint(x0 + 1, y0 + 1, x1.saturating_sub(1), band_end, band);
    }
    rgba
}
