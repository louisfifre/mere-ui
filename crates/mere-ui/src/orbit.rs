
use mere_layout::Style;
use mere_math::Vec2;
use mere_mesh::Orbit;

use crate::ui::{Resp, Ui};

#[derive(Clone, Debug)]
pub struct OrbitView {
    pub orbit: Orbit,
    pub wheel: bool,
    from: Option<Vec2>,
}

impl OrbitView {
    pub fn new(orbit: Orbit) -> OrbitView {
        OrbitView { orbit, wheel: true, from: None }
    }
}

impl Ui {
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
