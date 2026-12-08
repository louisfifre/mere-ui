//! The smallest way to try the saver window on a real desktop: a clear window that asks to close after
//! 30 frames, unless an input closes it first.

use mere_app::{App, Event, Gfx, WindowRequest};
use mere_math::Color;

struct Clear {
    frames: u32,
}

impl App for Clear {
    fn event(&mut self, _: Event) -> bool {
        false
    }
    fn start(&mut self, _: &mut dyn Gfx) {}
    fn frame(&mut self, gfx: &mut dyn Gfx, _: f32) -> bool {
        gfx.begin(Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 });
        gfx.end();
        self.frames += 1;
        mere_log::observe!(Info, "frame {}", self.frames);
        true
    }
    fn take_request(&mut self) -> Option<WindowRequest> {
        (self.frames >= 30).then_some(WindowRequest::Close)
    }
}

fn main() -> windows::core::Result<()> {
    let _log = mere_log::flush_on_drop();
    mere_log::add_sink(mere_log::stderr_sink(mere_log::Level::Info));
    mere_win32::run_saver("saver smoke", &mut Clear { frames: 0 })
}
