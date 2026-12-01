//! The window's behaviour, driven as the backend drives it (events, then a frame) on an offscreen picture: the grip
//! resizes the panel, its button puts it away, the bar moves the window, the cursor says what a press on the stage
//! does, C copies the settings, and a setting moved in the window is solved beside it.

use entry_viewer::model::{Model, ViewKind};
use entry_viewer::viewer::{PANEL_MIN, PANEL_W, Viewer};
use mere_app::{App, Button, Clipboard, Cursor, Edge, Event, Hit};
use mere_math::Vec2;
use mere_ui::Theme;
use mere_ui::tokens::{BAR, GAP_WIDE};
use mere_win32::Renderer;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

const SCREEN: (u32, u32) = (1920, 1080);
const WINDOW: (u32, u32) = (1600, 1000);
/// The grip's middle: the page's padding, the panel, half the gap.
const GRIP_X: f32 = GAP_WIDE + PANEL_W + GAP_WIDE / 2.0;

struct Run {
    v: Viewer,
    r: Renderer,
}

impl Run {
    fn new(v: Viewer) -> Run {
        let mut r = Renderer::offscreen(WINDOW.0, WINDOW.1, 1.0).expect("renderer");
        let mut v = v;
        v.start(&mut r);
        v.event(Event::Resized { width_px: WINDOW.0, height_px: WINDOW.1, scale: 1.0 });
        v.frame(&mut r, 0.0);
        Run { v, r }
    }

    fn send(&mut self, e: Event) {
        self.v.event(e);
        self.v.frame(&mut self.r, 0.0);
    }

    fn at(&mut self, x: f32, y: f32) {
        self.send(Event::PointerMoved { pos: Vec2::new(x, y) });
    }

    fn press(&mut self, x: f32, y: f32, clicks: u8) {
        self.at(x, y);
        self.send(Event::PointerDown { pos: Vec2::new(x, y), button: Button::Left, clicks });
        self.send(Event::PointerUp { pos: Vec2::new(x, y), button: Button::Left });
    }

    /// Where the stage starts: in the real grain the view fills it.
    fn stage_x(&self) -> u32 {
        self.v.last_view().expect("laid out").target[0]
    }
}

fn grain() -> Viewer {
    Viewer::new(Model::new(1, 0, SCREEN), Theme::dark()).view_kind(ViewKind::Grain { centre: (960, 540) }).at(2.0)
}

#[test]
fn the_grip_resizes_the_panel_and_a_double_press_gives_its_width_back() {
    let mut run = Run::new(grain());
    let first = run.stage_x();
    assert_eq!(first as f32, GRIP_X + GAP_WIDE / 2.0);
    run.at(GRIP_X, 500.0);
    run.send(Event::PointerDown { pos: Vec2::new(GRIP_X, 500.0), button: Button::Left, clicks: 1 });
    run.at(GRIP_X + 100.0, 520.0);
    run.send(Event::PointerUp { pos: Vec2::new(GRIP_X + 100.0, 520.0), button: Button::Left });
    assert_eq!(run.stage_x(), first + 100, "dragged 100 px to the right");
    // Once let go, the pointer moves nothing.
    run.at(GRIP_X + 300.0, 520.0);
    assert_eq!(run.stage_x(), first + 100);
    // Dragged far to the left, it stops at its least.
    let grip = GRIP_X + 100.0;
    run.at(grip, 500.0);
    run.send(Event::PointerDown { pos: Vec2::new(grip, 500.0), button: Button::Left, clicks: 1 });
    run.at(0.0, 500.0);
    run.send(Event::PointerUp { pos: Vec2::new(0.0, 500.0), button: Button::Left });
    assert_eq!(run.stage_x() as f32, GAP_WIDE + PANEL_MIN + GAP_WIDE);
    let grip = GAP_WIDE + PANEL_MIN + GAP_WIDE / 2.0;
    run.press(grip, 500.0, 1);
    run.at(grip, 500.0);
    run.send(Event::PointerDown { pos: Vec2::new(grip, 500.0), button: Button::Left, clicks: 2 });
    run.send(Event::PointerUp { pos: Vec2::new(grip, 500.0), button: Button::Left });
    assert_eq!(run.stage_x(), first, "a double press gives the first width back");
}

#[test]
fn the_panel_button_puts_the_panel_away_and_shows_it_again() {
    let mut run = Run::new(grain());
    let first = run.stage_x();
    // The panel's button is the bar's first, at its left end.
    run.press(20.0, BAR / 2.0, 1);
    assert_eq!(run.stage_x() as f32, GAP_WIDE, "the stage takes the whole width");
    run.press(20.0, BAR / 2.0, 1);
    assert_eq!(run.stage_x(), first);
}

#[test]
fn the_bar_moves_the_window_and_its_buttons_do_not() {
    let mut run = Run::new(grain());
    run.at(800.0, BAR / 2.0);
    assert_eq!(run.v.hit(Vec2::new(800.0, BAR / 2.0)), Hit::Caption, "the bar's empty middle drags the window");
    assert_eq!(run.v.hit(Vec2::new(20.0, BAR / 2.0)), Hit::Client, "the panel's button");
    assert_eq!(run.v.hit(Vec2::new(WINDOW.0 as f32 - 16.0, BAR / 2.0)), Hit::Client, "close");
    assert_eq!(run.v.hit(Vec2::new(800.0, 2.0)), Hit::Resize(Edge::N), "the top edge resizes");
    assert_eq!(run.v.hit(Vec2::new(800.0, 500.0)), Hit::Client, "the page");
    // Close asks the window to close.
    run.press(WINDOW.0 as f32 - 16.0, BAR / 2.0, 1);
    assert_eq!(run.v.take_request(), Some(mere_app::WindowRequest::Close));
}

#[test]
fn the_cursor_says_closer_on_the_whole_screen_and_back_from_the_grain() {
    let mut run = Run::new(Viewer::new(Model::new(1, 0, SCREEN), Theme::dark()).at(2.0));
    let [x, y, w, h] = run.v.last_view().unwrap().target;
    let (cx, cy) = ((x + w / 2) as f32, (y + h / 3) as f32);
    run.at(cx, cy);
    assert_eq!(run.v.cursor(), Cursor::ZoomIn);
    run.press(cx, cy, 1);
    assert!(matches!(run.v.last_view().unwrap().stride, 1), "a press shows the real grain");
    run.at(cx + 1.0, cy);
    assert_eq!(run.v.cursor(), Cursor::ZoomOut);
    run.press(cx + 1.0, cy, 1);
    assert!(run.v.last_view().unwrap().stride > 1, "a press shows the whole screen again");
}

#[derive(Clone, Default)]
struct Shared(Rc<RefCell<String>>);

impl Clipboard for Shared {
    fn get(&mut self) -> Option<String> {
        Some(self.0.borrow().clone())
    }
    fn set(&mut self, text: &str) {
        *self.0.borrow_mut() = text.to_string();
    }
}

#[test]
fn c_copies_the_line_that_starts_these_settings_again() {
    let clip = Shared::default();
    let mut model = Model::new(9, 0, (320, 180));
    model.set("entry_roughness", 0.3).unwrap();
    let want = model.command_line();
    let mut run = Run::new(Viewer::new(model, Theme::dark()).live(Box::new(clip.clone())));
    run.send(Event::Char { ch: 'c' });
    assert_eq!(*clip.0.borrow(), want);
}

#[test]
fn a_setting_moved_in_the_window_is_solved_beside_it() {
    // At 4K a solve takes about 100 ms: the frame that asks for it must not wait for it.
    let mut run = Run::new(Viewer::new(Model::new(1, 0, (3840, 2160)), Theme::dark()).live(Box::new(Shared::default())));
    run.v.model().set("entry_seconds", 4.0).unwrap();
    let t = Instant::now();
    run.v.frame(&mut run.r, 0.0);
    let frame = t.elapsed();
    let before = run.v.entry_end();
    assert!(run.v.solving(), "the solve was asked");
    assert!(frame < Duration::from_millis(50), "the frame waited {frame:?}");
    while run.v.solving() {
        assert!(t.elapsed() < Duration::from_secs(10), "the solve never came back");
        run.v.frame(&mut run.r, 0.0);
    }
    // The window shows the entry of the settings moved: its end is the model's own for them.
    let want = run.v.model().entry().end();
    assert_eq!(run.v.entry_end(), want);
    assert!(before != want, "the move did not change the end, so the test proves nothing");
}
