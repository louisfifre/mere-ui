//! The orbit view: a 3D view the application draws itself. The kit only turns the camera from the pointer
//! and gives the rect, so the library still draws no 3D (`docs/layers.md`).

use mere_layout::Style;
use mere_math::Vec2;
use mere_mesh::Orbit;

use crate::ui::{Resp, Ui};

/// The camera an orbit view turns, and what the view keeps between frames.
#[derive(Clone, Debug)]
pub struct OrbitView {
    pub orbit: Orbit,
    /// Whether the wheel over the view moves the camera closer or away. True by default.
    pub wheel: bool,
    /// Where the pointer was on the last frame of a drag; None when no drag is under way.
    from: Option<Vec2>,
}

impl OrbitView {
    pub fn new(orbit: Orbit) -> OrbitView {
        OrbitView { orbit, wheel: true, from: None }
    }
}

impl Ui {
    /// A box the application fills with its 3D: after `end_frame`, `ui.rect(resp.id)` is the viewport to give
    /// `Gfx::draw_mesh`, and the application calls `view.orbit.step(seconds)` each frame and asks for the next
    /// one while it returns true. A drag that starts on the box turns the camera; the wheel over it zooms
    /// when `view.wheel`.
    pub fn orbit_view(&mut self, key: &str, style: Style, view: &mut OrbitView) -> Resp {
        self.canvas(key, style, |ui, resp| {
            if let Some(rect) = resp.rect {
                if view.wheel {
                    if let Some((notches, _)) = ui.take_wheel(resp.id) {
                        view.orbit.zoom(notches);
                    }
                }
                let pointer = ui.pointer();
                if resp.pressed {
                    view.from = pointer;
                }
                if let (Some(from), Some(p)) = (view.from, pointer) {
                    view.orbit.drag(p.x - from.x, p.y - from.y, rect.h);
                    view.from = Some(p);
                }
                if !resp.held {
                    view.from = None;
                }
            }
            Vec::new()
        })
    }
}
