//! The slider and the curve editor, driven through the `Ui` across frames like a person would.

use mere_app::{Button, Event, Key};
use mere_layout::{Edges, Style};
use mere_math::Vec2;
use mere_ui::{CurveEdit, NumberSpec, Theme, Ui, bezier_point, curve_edit, slider, slider_value};

const SIZE: Vec2 = Vec2::new(400.0, 300.0);
const SPEC: NumberSpec = NumberSpec { min: 0.0, max: 100.0, step: 5.0 };
const WIDTH: f32 = 112.0;
const SIDE: f32 = 200.0;

fn pad() -> Style {
    Style { pad: Edges::new(30.0, 0.0, 0.0, 40.0), ..Style::default() }
}

struct Bench {
    ui: Ui,
    value: f64,
    curve: [f64; 4],
    state: CurveEdit,
}

impl Bench {
    fn new() -> Bench {
        Bench { ui: Ui::new(Theme::dark()), value: 20.0, curve: [0.25, 0.1, 0.75, 0.9], state: CurveEdit::default() }
    }
    fn slider_frame(&mut self) {
        self.ui.begin_frame(SIZE);
        let (ui, value) = (&mut self.ui, &mut self.value);
        ui.node("outer", pad(), |ui| {
            slider(ui, "s", value, SPEC, WIDTH);
        });
        self.ui.end_frame();
    }
    fn curve_frame(&mut self) {
        self.ui.begin_frame(SIZE);
        let (ui, curve, state) = (&mut self.ui, &mut self.curve, &mut self.state);
        ui.node("outer", pad(), |ui| {
            curve_edit(ui, "c", curve, SIDE, state);
        });
        self.ui.end_frame();
    }
    /// Where the widget's top-left corner is, after a frame.
    fn origin(&self, key: &str) -> Vec2 {
        let id = mere_ui::Id::ROOT.child("outer").child(key);
        let r = self.ui.rect(id).expect("drawn");
        Vec2::new(r.x, r.y)
    }
    fn mv(&mut self, p: Vec2) {
        self.ui.event(&Event::PointerMoved { pos: p });
    }
    fn down(&mut self, p: Vec2) {
        self.ui.event(&Event::PointerDown { pos: p, button: Button::Left, clicks: 1 });
    }
    fn up(&mut self, p: Vec2) {
        self.ui.event(&Event::PointerUp { pos: p, button: Button::Left });
    }
    fn key(&mut self, key: Key) {
        self.ui.event(&Event::Key { key, mods: Default::default() });
    }
}

/// Press the slider at x (from its left edge), leaving the button down.
fn slider_press(b: &mut Bench, x: f32) -> Vec2 {
    b.slider_frame();
    let o = b.origin("s");
    let p = Vec2::new(o.x + x, o.y + 12.0);
    b.mv(p);
    b.slider_frame();
    b.down(p);
    b.slider_frame();
    p
}

#[test]
fn a_press_sets_the_snapped_value() {
    let mut b = Bench::new();
    // The thumb's travel is the width less 6 px at each end: half of it is 50 on 0..100.
    slider_press(&mut b, 6.0 + 50.0);
    assert_eq!(b.value, 50.0);
    let mut b = Bench::new();
    // 0.33 of the travel is 33 on the scale: the nearest multiple of 5 is 35.
    slider_press(&mut b, 6.0 + 33.0);
    assert_eq!(b.value, slider_value(SPEC, 0.33));
    assert_eq!(b.value, 35.0);
}

#[test]
fn a_drag_past_the_end_clamps_to_max_and_before_the_start_to_min() {
    let mut b = Bench::new();
    let p = slider_press(&mut b, 50.0);
    b.mv(Vec2::new(p.x + 500.0, p.y));
    b.slider_frame();
    assert_eq!(b.value, 100.0);
    b.mv(Vec2::new(p.x - 500.0, p.y));
    b.slider_frame();
    assert_eq!(b.value, 0.0);
}

#[test]
fn arrow_keys_move_one_step_and_end_gives_max() {
    let mut b = Bench::new();
    let p = slider_press(&mut b, 6.0 + 50.0);
    b.up(p);
    b.slider_frame();
    assert_eq!(b.value, 50.0);
    b.key(Key::Right);
    b.slider_frame();
    assert_eq!(b.value, 55.0);
    b.key(Key::Left);
    b.key(Key::Left);
    b.slider_frame();
    assert_eq!(b.value, 45.0);
    b.key(Key::End);
    b.slider_frame();
    assert_eq!(b.value, 100.0);
    b.key(Key::Home);
    b.slider_frame();
    assert_eq!(b.value, 0.0);
}

#[test]
fn slider_value_snaps_clamps_and_rounds_to_the_step_digits() {
    let spec = NumberSpec { min: 0.5, max: 1.5, step: 0.025 };
    assert_eq!(slider_value(spec, -3.0), 0.5);
    assert_eq!(slider_value(spec, 7.0), 1.5);
    assert_eq!(slider_value(spec, 0.521), 1.025);
}

/// Press near handle 1 (at its place), leaving the button down.
fn curve_press(b: &mut Bench, at: Vec2) -> Vec2 {
    b.curve_frame();
    let o = b.origin("c");
    let p = Vec2::new(o.x + at.x, o.y + at.y);
    b.mv(p);
    b.curve_frame();
    b.down(p);
    b.curve_frame();
    p
}

/// Handle 1 of [0.25, 0.1, ..] on a 200 px square, y up: (50, 180).
const H1: Vec2 = Vec2::new(50.0, 180.0);

#[test]
fn dragging_handle_one_sets_its_point_and_leaves_the_other() {
    let mut b = Bench::new();
    let p = curve_press(&mut b, H1);
    assert_eq!(b.curve, [0.25, 0.1, 0.75, 0.9], "a press on the handle itself moves nothing visible");
    // 121 px across and 60 px down from the top: x 0.605 -> 0.61 (or 0.6), y up 0.7.
    b.mv(Vec2::new(p.x - H1.x + 121.0, p.y - H1.y + 60.0));
    b.curve_frame();
    let x = ((121.0f64 / 200.0) * 100.0).round() / 100.0;
    assert_eq!(b.curve[0], x);
    assert_eq!(b.curve[1], 0.7);
    assert_eq!((b.curve[2], b.curve[3]), (0.75, 0.9));
}

#[test]
fn dragging_beyond_the_box_clamps_to_the_unit_square() {
    let mut b = Bench::new();
    let p = curve_press(&mut b, H1);
    b.mv(Vec2::new(p.x - H1.x - 80.0, p.y - H1.y + 700.0));
    b.curve_frame();
    assert_eq!((b.curve[0], b.curve[1]), (0.0, 0.0));
    b.mv(Vec2::new(p.x - H1.x + 900.0, p.y - H1.y - 400.0));
    b.curve_frame();
    assert_eq!((b.curve[0], b.curve[1]), (1.0, 1.0));
    assert_eq!((b.curve[2], b.curve[3]), (0.75, 0.9));
}

#[test]
fn a_press_far_from_both_handles_moves_nothing() {
    let mut b = Bench::new();
    let p = curve_press(&mut b, Vec2::new(100.0, 100.0));
    b.mv(Vec2::new(p.x + 30.0, p.y + 30.0));
    b.curve_frame();
    assert_eq!(b.curve, [0.25, 0.1, 0.75, 0.9]);
}

#[test]
fn keys_move_the_selected_handle_a_hundredth() {
    let mut b = Bench::new();
    let p = curve_press(&mut b, H1);
    b.up(p);
    b.curve_frame();
    b.key(Key::Right);
    b.key(Key::Up);
    b.curve_frame();
    assert_eq!((b.curve[0], b.curve[1]), (0.26, 0.11));
    b.key(Key::End);
    b.key(Key::Left);
    b.curve_frame();
    assert_eq!((b.curve[2], b.curve[3]), (0.74, 0.9));
    assert_eq!((b.curve[0], b.curve[1]), (0.26, 0.11));
}

#[test]
fn bezier_point_ends_and_diagonal() {
    let c = [0.3, 0.2, 0.6, 0.9];
    assert_eq!(bezier_point(&c, 0.0), (0.0, 0.0));
    assert_eq!(bezier_point(&c, 1.0), (1.0, 1.0));
    for n in 0..=10 {
        let t = n as f64 / 10.0;
        let (x, y) = bezier_point(&[0.0, 0.0, 1.0, 1.0], t);
        // On the diagonal, though t is not x: the control points pull the parameter, not the path.
        assert!((x - y).abs() < 1e-12, "t = {t}: ({x}, {y})");
    }
}
