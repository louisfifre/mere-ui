//! The orbit view turns and zooms an `Orbit` exactly as `Orbit`'s own methods do.

use mere_app::{Button, Event};
use mere_layout::{Dim, Edges, Style};
use mere_math::{Vec2, Vec3};
use mere_mesh::Orbit;
use mere_ui::{OrbitView, Theme, Ui};

const SIZE: Vec2 = Vec2::new(400.0, 300.0);

fn start() -> Orbit {
    Orbit::new(Vec3::default(), Vec3::new(0.0, 300.0, 400.0))
}

/// A 200 x 100 view inside a padded box; returns its rect.
fn frame(ui: &mut Ui, view: &mut OrbitView) -> mere_math::Rect {
    ui.begin_frame(SIZE);
    let mut id = None;
    ui.node("outer", Style { pad: Edges::new(30.0, 0.0, 0.0, 40.0), ..Style::default() }, |ui| {
        let style = Style { w: Dim::Px(200.0), h: Dim::Px(100.0), shrink: 0.0, ..Style::default() };
        id = Some(ui.orbit_view("view", style, view).id);
    });
    ui.end_frame();
    ui.rect(id.unwrap()).expect("drawn once")
}

fn settled(mut o: Orbit) -> Vec3 {
    o.step(10.0);
    o.eye()
}

fn near(a: Vec3, b: Vec3) {
    assert!((a - b).length() < 1e-3, "{a:?} vs {b:?}");
}

#[test]
fn a_drag_on_the_view_turns_the_camera_as_orbit_drag_does() {
    let mut ui = Ui::new(Theme::dark());
    let mut view = OrbitView::new(start());
    let r = frame(&mut ui, &mut view);
    let c = Vec2::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
    ui.event(&Event::PointerMoved { pos: c });
    frame(&mut ui, &mut view);
    ui.event(&Event::PointerDown { pos: c, button: Button::Left, clicks: 1 });
    frame(&mut ui, &mut view);
    let to = Vec2::new(c.x + 30.0, c.y + 10.0);
    ui.event(&Event::PointerMoved { pos: to });
    frame(&mut ui, &mut view);
    ui.event(&Event::PointerUp { pos: to, button: Button::Left });
    frame(&mut ui, &mut view);

    let mut expected = start();
    expected.drag(30.0, 10.0, 100.0);
    near(settled(view.orbit.clone()), settled(expected));
    assert!((settled(view.orbit.clone()) - settled(start())).length() > 1.0, "the camera moved");
}

#[test]
fn a_drag_that_starts_outside_does_not_turn_it() {
    let mut ui = Ui::new(Theme::dark());
    let mut view = OrbitView::new(start());
    let r = frame(&mut ui, &mut view);
    let outside = Vec2::new(r.x + r.w + 50.0, r.y + r.h / 2.0);
    ui.event(&Event::PointerMoved { pos: outside });
    frame(&mut ui, &mut view);
    ui.event(&Event::PointerDown { pos: outside, button: Button::Left, clicks: 1 });
    frame(&mut ui, &mut view);
    ui.event(&Event::PointerMoved { pos: Vec2::new(r.x + 20.0, r.y + 20.0) });
    frame(&mut ui, &mut view);
    ui.event(&Event::PointerMoved { pos: Vec2::new(r.x + 60.0, r.y + 40.0) });
    frame(&mut ui, &mut view);
    near(settled(view.orbit.clone()), settled(start()));
}

#[test]
fn the_wheel_zooms_only_when_allowed() {
    for allowed in [true, false] {
        let mut ui = Ui::new(Theme::dark());
        let mut view = OrbitView::new(start());
        view.wheel = allowed;
        let r = frame(&mut ui, &mut view);
        let c = Vec2::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
        ui.event(&Event::PointerMoved { pos: c });
        frame(&mut ui, &mut view);
        // The event's delta is the notches `Input::feed` adds to `wheel`.
        ui.event(&Event::Wheel { pos: c, delta: 1.0 });
        frame(&mut ui, &mut view);
        let mut expected = start();
        if allowed {
            expected.zoom(1.0);
            assert!((settled(expected.clone()) - settled(start())).length() > 1.0);
        }
        near(settled(view.orbit.clone()), settled(expected));
    }
}
