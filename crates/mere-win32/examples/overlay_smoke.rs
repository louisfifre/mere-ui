//! The smallest way to try the overlay window: a translucent panel with a moving line in the primary
//! display's top-left corner, above every window, that the pointer goes through. Click and type in the
//! window under it to see that it keeps the focus. It closes after 10 seconds, or after the seconds given:
//! cargo run -p mere-win32 --example overlay_smoke -- 30

use mere_app::{App, Event, Gfx, WindowRequest};
use mere_draw::DrawList;
use mere_math::{Color, Rect, Vec2};

struct Panel {
    seconds: f32,
    time: f32,
}

impl App for Panel {
    fn event(&mut self, _: Event) -> bool {
        false
    }
    fn start(&mut self, _: &mut dyn Gfx) {}
    fn frame(&mut self, gfx: &mut dyn Gfx, step: f32) -> bool {
        self.time += step;
        let (w, h) = gfx.size_px();
        let s = gfx.scale();
        let (w, h) = (w as f32 / s, h as f32 / s);
        // A ground of alpha 0: the desktop and the game show through everything the list leaves clear.
        gfx.begin(Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 });
        let mut list = DrawList::default();
        list.fill(Rect::new(0.0, 0.0, w, h), Color::hex(0x101418).with_alpha(0.6));
        list.text(Vec2::new(12.0, 10.0), format!("overlay {:.1} s", self.time), 14.0, Color::hex(0xe8ecef));
        let points = (0..=64)
            .map(|i| {
                let x = i as f32 / 64.0;
                Vec2::new(12.0 + x * (w - 24.0), h * 0.62 + (x * 9.0 + self.time * 3.0).sin() * h * 0.22)
            })
            .collect();
        list.polyline(points, 2.0, Color::hex(0x6cc4ff));
        gfx.draw_list(&list);
        gfx.end();
        true
    }
    fn take_request(&mut self) -> Option<WindowRequest> {
        (self.time >= self.seconds).then_some(WindowRequest::Close)
    }
}

fn main() -> windows::core::Result<()> {
    let _log = mere_log::flush_on_drop();
    mere_log::add_sink(mere_log::stderr_sink(mere_log::Level::Info));
    let seconds = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(10.0);
    let [left, top, ..] = mere_win32::primary_display().unwrap_or([0, 0, 0, 0]);
    let area = [left + 40, top + 40, left + 40 + 360, top + 40 + 160];
    mere_win32::run_overlay("overlay smoke", area, &mut Panel { seconds, time: 0.0 })
}
