//! What the widgets do, checked in pixels. The cards show every state as a picture; these tests drive a widget
//! in a `Ui` with the events a person would send (pointer, keys, characters, the input method) and read the
//! frame the renderer draws, so that a colour or a caret that goes wrong fails here. Positions come from the
//! widget's own rect and the kit's constants; colours from the theme.

use mere_app::{Button, Event, Gfx, Ime, Key, Mods};
use mere_draw::{Cmd, DrawList};
use mere_math::{Color, Rect, Vec2};
use mere_layout::{Dim, Insets, Position, Style};
use mere_ui::tokens::{FADE_DIM, FADE_DISABLED, FADE_LIT, FRAME, GAP_TIGHT, INSET, INSET_TIGHT};
use mere_ui::{TOGGLE_H, TOGGLE_W};
use mere_ui::{
    ActionLook, ActionOpts, SplitOpts, FieldOpts, GUTTER, Icon, IconLook, IconOpts, Id, ImmediateRow, ListRow, MARK_SIZE, MenuOpts, NumberSpec, Trigger, SelectionRow, Selector,
    SelectorOpts, RowOpts, ScrollOpts, THUMB_W, TextLook, Theme, Tone, Ui, scroll_style, text_width, PointListEdit, point_list_edit, Series, series_graph,
};
use mere_win32::Renderer;

const SIZE: (u32, u32) = (400, 300);
const NONE: Mods = Mods { ctrl: false, shift: false };
const CTRL: Mods = Mods { ctrl: true, shift: false };
const SHIFT: Mods = Mods { ctrl: false, shift: true };

fn both(check: fn(Theme)) {
    check(Theme::dark());
    check(Theme::light());
}

fn at(x: f32, y: f32) -> Style {
    Style {
        position: Position::Absolute,
        inset: Insets { left: Dim::Px(x), top: Dim::Px(y), right: Dim::Auto, bottom: Dim::Auto },
        ..Style::default()
    }
}

/// A frame as pixels.
struct Pic {
    rgba: Vec<u8>,
}

impl Pic {
    fn of(theme: Theme, list: &DrawList) -> Pic {
        let mut r = Renderer::offscreen(SIZE.0, SIZE.1, 1.0).expect("offscreen renderer");
        r.begin(theme.ground);
        r.draw_list(list);
        r.end();
        Pic { rgba: r.read_rgba().unwrap() }
    }

    fn at(&self, x: f32, y: f32) -> [u8; 3] {
        let i = (y as usize * SIZE.0 as usize + x as usize) * 4;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2]]
    }

    fn is(&self, x: f32, y: f32, want: Color, what: &str) {
        let w = [want.r, want.g, want.b].map(|v| (v * 255.0).round() as i32);
        let got = self.at(x, y);
        assert!(got.iter().zip(w).all(|(a, b)| (*a as i32 - b).abs() <= 1), "{what} at ({x}, {y}): got {got:?}, want {w:?}");
    }
}

/// One `Ui` driven by events, the way the backend drives an application.
struct Scene {
    ui: Ui,
    theme: Theme,
}

impl Scene {
    fn new(theme: Theme) -> Scene {
        Scene { ui: Ui::new(theme), theme }
    }

    fn frame(&mut self, build: impl FnOnce(&mut Ui)) -> DrawList {
        self.ui.begin_frame(Vec2::new(SIZE.0 as f32, SIZE.1 as f32));
        build(&mut self.ui);
        self.ui.end_frame().clone()
    }

    fn pic(&self, list: &DrawList) -> Pic {
        Pic::of(self.theme, list)
    }

    fn rect(&self, id: Id) -> Rect {
        self.ui.rect(id).expect("the widget was laid out")
    }

    fn pointer(&mut self, p: Vec2) {
        self.ui.event(&Event::PointerMoved { pos: p });
    }

    fn click(&mut self, p: Vec2, clicks: u8) {
        self.pointer(p);
        self.ui.event(&Event::PointerDown { pos: p, button: Button::Left, clicks });
        self.ui.event(&Event::PointerUp { pos: p, button: Button::Left });
    }

    fn key(&mut self, key: Key, mods: Mods, n: usize) {
        for _ in 0..n {
            self.ui.event(&Event::Key { key, mods });
        }
    }

    fn ime(&mut self, i: Ime) {
        self.ui.event(&Event::Ime(i));
    }
}

fn centre(r: Rect) -> Vec2 {
    Vec2::new(r.x + r.w / 2.0, r.y + r.h / 2.0)
}

// ---- buttons, toggle, icon buttons ----

/// One primary button alone, at (20, 20) and 180 wide, with the pointer put as asked.
fn primary(theme: Theme, disabled: bool, pointer: bool, held: bool) -> (Pic, Rect) {
    let mut sc = Scene::new(theme);
    let build = |ui: &mut Ui| {
        let w = Style { w: Dim::Px(180.0), ..at(20.0, 20.0) };
        let mut id = None;
        ui.node("go", w, |ui| id = Some(ui.action_with("generate", "Generate", ActionLook::Primary, ActionOpts { disabled, grow: 1.0 }).id));
        id.unwrap()
    };
    let id = {
        let mut id = None;
        sc.frame(|ui| id = Some(build(ui)));
        id.unwrap()
    };
    let r = sc.rect(id);
    if pointer {
        sc.pointer(centre(r));
        if held {
            sc.ui.event(&Event::PointerDown { pos: centre(r), button: Button::Left, clicks: 1 });
        }
    }
    let list = sc.frame(|ui| {
        build(ui);
    });
    (sc.pic(&list), r)
}

#[test]
fn the_primary_button_is_filled_lit_under_the_pointer_and_set_back_when_disabled() {
    both(|t| {
        // A point inside the box, left of the word.
        let (x, y) = (|r: Rect| (r.x + 3.0, r.y + r.h / 2.0))(primary(t, false, false, false).1);
        let (rest, _) = primary(t, false, false, false);
        rest.is(x, y, t.fill, "primary rest fill");
        let (hover, _) = primary(t, false, true, false);
        hover.is(x, y, t.faded(t.fill, FADE_LIT), "primary hover");
        // Held is the hover look: the two boxes are the same picture.
        let (held, r) = primary(t, false, true, true);
        for py in r.y as usize..(r.y + r.h) as usize {
            for px in r.x as usize..(r.x + r.w) as usize {
                let (a, b) = (hover.at(px as f32, py as f32), held.at(px as f32, py as f32));
                assert!(a.iter().zip(b).all(|(p, q)| (*p as i32 - q as i32).abs() <= 2), "held differs from hover at {px},{py}");
            }
        }
        // Disabled: no fill, a frame in the edge colour, and the pointer on it changes nothing.
        for pointer in [false, true] {
            let (off, r) = primary(t, true, pointer, false);
            off.is(x, y, t.ground, "primary disabled has no fill");
            off.is(r.x, y, t.edge, "primary disabled frame");
        }
    });
}

fn toggle(theme: Theme, on: bool, pointer: bool) -> (Pic, Rect) {
    let mut sc = Scene::new(theme);
    let mut on = on;
    let mut id = None;
    sc.frame(|ui| {
        ui.node("t", at(20.0, 20.0), |ui| id = Some(ui.toggle("field", &mut on, "on", "off").id));
    });
    let r = sc.rect(id.unwrap());
    if pointer {
        sc.pointer(centre(r));
    }
    let list = sc.frame(|ui| {
        ui.node("t", at(20.0, 20.0), |ui| {
            ui.toggle("field", &mut on, "on", "off");
        });
    });
    (sc.pic(&list), r)
}

#[test]
fn the_off_switch_frame_takes_the_text_colour_under_the_pointer() {
    both(|t| {
        let (rest, r) = toggle(t, false, false);
        // The frame's top line, away from the corners; the switch is the box's left part, centred in its height.
        let (x, top) = (r.x + TOGGLE_W / 2.0, r.y + (r.h - TOGGLE_H) / 2.0);
        rest.is(x, top, t.edge, "switch frame at rest");
        rest.is(x, top + TOGGLE_H / 2.0, t.ground, "an off switch is hollow");
        let (hover, _) = toggle(t, false, true);
        hover.is(x, top, t.text, "switch frame on hover");
    });
}

#[test]
fn the_on_switch_is_filled_with_a_square_knob_on_the_right() {
    both(|t| {
        let (pic, r) = toggle(t, true, false);
        let top = r.y + (r.h - TOGGLE_H) / 2.0;
        let mid = top + TOGGLE_H / 2.0;
        pic.is(r.x + 2.0, mid, t.fill, "the fill, left of the knob");
        pic.is(r.x + TOGGLE_W - 8.0, mid, t.on_fill, "the knob's body, right");
        pic.is(r.x + 8.0, mid, t.fill, "no knob on the left");
    });
}
const PLAY: &str = "M15 11h-2V9h2zm0 4h-2v-2h2zm-2 2h-2v-2h2zm0-8h-2V7h2zm-2-2H9V5h2zM9 21H7V3h2zm6-8h2v-2h-2zm-6 4h2v2H9z";

fn icon_action(theme: Theme, look: IconLook, pressed: bool, pointer: bool) -> (Pic, Rect) {
    let mut sc = Scene::new(theme);
    let icon = Icon::parse(PLAY, 24.0).unwrap();
    let opts = IconOpts { pressed, disabled: false, joined: false, marker: None };
    let mut id = None;
    sc.frame(|ui| {
        ui.node("i", at(20.0, 20.0), |ui| id = Some(ui.icon_action("b", &icon, look, opts).id));
    });
    let r = sc.rect(id.unwrap());
    if pointer {
        sc.pointer(centre(r));
    }
    let list = sc.frame(|ui| {
        ui.node("i", at(20.0, 20.0), |ui| {
            ui.icon_action("b", &icon, look, opts);
        });
    });
    (sc.pic(&list), r)
}

#[test]
fn the_icon_buttons_frame_fill_and_lighten_as_the_design_says() {
    both(|t| {
        // Square: framed in the edge, the frame and the icon take the text colour under the pointer, and a
        // pressed one is filled in reverse.
        let (rest, r) = icon_action(t, IconLook::Square, false, false);
        rest.is(r.x + r.w / 2.0, r.y, t.edge, "square rest frame");
        let (hover, _) = icon_action(t, IconLook::Square, false, true);
        hover.is(r.x + r.w / 2.0, r.y, t.text, "square hover frame");
        let (pressed, _) = icon_action(t, IconLook::Square, true, false);
        pressed.is(r.x + 3.0, r.y + 3.0, t.fill, "square pressed fill");
        // Filled: the fill at rest, lit under the pointer.
        let (rest, r) = icon_action(t, IconLook::Filled, false, false);
        rest.is(r.x + 3.0, r.y + 3.0, t.fill, "filled rest");
        let (hover, _) = icon_action(t, IconLook::Filled, false, true);
        hover.is(r.x + 3.0, r.y + 3.0, t.faded(t.fill, FADE_LIT), "filled hover");
        // Caption: no frame and no fill at rest.
        let (rest, r) = icon_action(t, IconLook::Caption, false, false);
        rest.is(r.x, r.y, t.ground, "caption rest has no frame");
    });
}

// ---- fields ----

fn field_at(ui: &mut Ui, s: &mut String, opts: FieldOpts) -> Id {
    let mut id = None;
    ui.node("f", at(20.0, 20.0), |ui| id = Some(ui.text_field("seed", s, FieldOpts { width: Dim::Px(240.0), ..opts }).resp.id));
    id.unwrap()
}

/// A field of ten spaces (no ink to confuse a caret or a selection), clicked into focus.
fn spaces(theme: Theme) -> (Scene, String, Rect) {
    let mut sc = Scene::new(theme);
    let mut s = " ".repeat(10);
    let mut id = None;
    sc.frame(|ui| id = Some(field_at(ui, &mut s, FieldOpts::default())));
    let r = sc.rect(id.unwrap());
    // The content box starts FRAME + INSET in; the click is on the field's far right, so the caret goes to the end.
    sc.click(Vec2::new(r.x + r.w - 2.0, r.y + r.h / 2.0), 1);
    (sc, s, r)
}

/// The x of the content box's column `col`.
fn col_x(theme: Theme, r: Rect, col: usize) -> f32 {
    r.x + FRAME + INSET + text_width(&" ".repeat(col), theme.body)
}

#[test]
fn a_focused_field_frames_in_the_text_colour_and_shows_its_caret_where_the_keys_put_it() {
    both(|t| {
        let (mut sc, mut s, r) = spaces(t);
        let mid = r.y + r.h / 2.0;
        let list = sc.frame(|ui| {
            field_at(ui, &mut s, FieldOpts::default());
        });
        sc.pic(&list).is(r.x + r.w / 2.0, r.y, t.text, "focused frame");
        // Home then Right x4: the caret stands at column 4.
        sc.key(Key::Home, NONE, 1);
        sc.key(Key::Right, NONE, 4);
        let list = sc.frame(|ui| {
            field_at(ui, &mut s, FieldOpts::default());
        });
        let pic = sc.pic(&list);
        let x = col_x(t, r, 4).round();
        pic.is(x, mid, t.text, "caret at column 4");
        pic.is(col_x(t, r, 2).round(), mid, t.ground, "no caret at column 2");
        // Shift+Right x4 from column 4: the caret hides and the selection covers columns 4..8.
        sc.key(Key::Right, SHIFT, 4);
        let list = sc.frame(|ui| {
            field_at(ui, &mut s, FieldOpts::default());
        });
        let pic = sc.pic(&list);
        pic.is(col_x(t, r, 6), mid, t.select, "selection inside columns 4..8");
        pic.is(col_x(t, r, 2), mid, t.ground, "no selection before column 4");
        // Escape leaves the field: the frame goes back to the hairline.
        sc.key(Key::Escape, NONE, 1);
        let list = sc.frame(|ui| {
            field_at(ui, &mut s, FieldOpts::default());
        });
        sc.pic(&list).is(r.x + r.w / 2.0, r.y, t.edge, "blurred frame");
    });
}

#[test]
fn a_long_text_scrolls_so_that_the_caret_stays_in_the_content_box() {
    both(|t| {
        let mut sc = Scene::new(t);
        let mut s = String::new();
        let mut id = None;
        sc.frame(|ui| id = Some(field_at(ui, &mut s, FieldOpts::default())));
        let r = sc.rect(id.unwrap());
        sc.click(centre(r), 1);
        for ch in "the quick brown fox jumps over the lazy dog".chars() {
            sc.ui.event(&Event::Char { ch });
        }
        let list = sc.frame(|ui| {
            field_at(ui, &mut s, FieldOpts::default());
        });
        let pic = sc.pic(&list);
        // The caret is the last thing on the line: the last text-coloured column inside the box is at its right
        // edge, and nothing is drawn right of the frame.
        let mid = r.y + r.h / 2.0;
        let right = r.x + r.w - FRAME - INSET;
        let lit = (right as usize - 2..=right as usize + 1).any(|x| pic.at(x as f32, mid) == [(t.text.r * 255.0).round() as u8, (t.text.g * 255.0).round() as u8, (t.text.b * 255.0).round() as u8]);
        assert!(lit, "the caret is not at the right edge of the content box");
        pic.is(r.x + r.w + 2.0, mid, t.ground, "nothing right of the frame");
    });
}

fn number_row(ui: &mut Ui, v: &mut f64) -> Id {
    let mut id = None;
    let spec = NumberSpec { min: 0.5, max: 3.0, step: 0.025 };
    ui.node("n", at(20.0, 100.0), |ui| id = Some(ui.number("field", v, spec).resp.id));
    id.unwrap()
}

#[test]
fn a_number_field_steps_with_the_arrows_and_clamps_on_enter() {
    both(|t| {
        let mut sc = Scene::new(t);
        let mut v = 1.0;
        let mut id = None;
        sc.frame(|ui| id = Some(number_row(ui, &mut v)));
        let r = sc.rect(id.unwrap());
        sc.click(centre(r), 1);
        sc.key(Key::Up, NONE, 1);
        sc.frame(|ui| {
            number_row(ui, &mut v);
        });
        sc.key(Key::Up, NONE, 1);
        let list = sc.frame(|ui| {
            number_row(ui, &mut v);
        });
        assert!((v - 1.05).abs() < 1e-9, "two steps up from 1 give {v}");
        sc.pic(&list).is(r.x + r.w / 2.0, r.y, t.text, "focused number frame");
        // 9 typed over everything, then Enter: clamped to the maximum, and the field leaves the keyboard.
        sc.key(Key::A, CTRL, 1);
        sc.ui.event(&Event::Char { ch: '9' });
        sc.frame(|ui| {
            number_row(ui, &mut v);
        });
        sc.key(Key::Enter, NONE, 1);
        let list = sc.frame(|ui| {
            number_row(ui, &mut v);
        });
        assert_eq!(v, 3.0);
        sc.pic(&list).is(r.x + r.w / 2.0, r.y, t.edge, "blurred number frame");
    });
}

// ---- the input method ----

/// The fills one pixel high under the field's text: a composition's underline.
fn underlines(list: &DrawList, r: Rect) -> Vec<Rect> {
    list.cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Fill { rect, .. } if rect.h == 1.0 && rect.x > r.x + FRAME && rect.x + rect.w < r.x + r.w && rect.y > r.y + FRAME && rect.y < r.y + r.h - FRAME => Some(*rect),
            _ => None,
        })
        .collect()
}

#[test]
fn a_composition_is_underlined_and_a_commit_or_a_cancel_removes_the_underline() {
    both(|t| {
        let mut sc = Scene::new(t);
        let mut s = "world ".to_string();
        let mut id = None;
        sc.frame(|ui| id = Some(field_at(ui, &mut s, FieldOpts::default())));
        let r = sc.rect(id.unwrap());
        sc.click(Vec2::new(r.x + r.w - 2.0, r.y + r.h / 2.0), 1);
        let build = |sc: &mut Scene, s: &mut String| {
            sc.frame(|ui| {
                field_at(ui, s, FieldOpts::default());
            })
        };
        build(&mut sc, &mut s);
        // Composing: the composition starts where the text ends, is as wide as its cells and is underlined in the text colour.
        sc.ime(Ime::Start);
        sc.ime(Ime::Update { text: "にほんご".into(), cursor: 4 });
        let list = build(&mut sc, &mut s);
        let start = r.x + FRAME + INSET + text_width("world ", t.body);
        let lines = underlines(&list, r);
        assert_eq!(lines.len(), 1, "one underline under the composition: {lines:?}");
        assert!((lines[0].x - start).abs() < 0.6, "the underline starts at the end of the text");
        assert!(lines[0].w > text_width("にほんご", t.body) - 1.0, "the underline spans the composition");
        let pic = sc.pic(&list);
        pic.is((lines[0].x + 4.0).round(), lines[0].y, t.text, "underline pixel");
        assert!(sc.ui.ime_spot().is_some(), "the input method follows the caret of the focused field");
        assert_eq!(s, "world ", "the text is not the field's value until it is committed");

        // Committed: the text joins the value and the underline goes.
        sc.ime(Ime::Update { text: "日本語".into(), cursor: 3 });
        sc.ime(Ime::Commit { text: "日本語".into() });
        sc.ime(Ime::End);
        let list = build(&mut sc, &mut s);
        assert_eq!(s, "world 日本語");
        assert!(underlines(&list, r).is_empty(), "a commit leaves no underline");

        // Cancelled: an empty update and the end leave the value as it was.
        sc.ime(Ime::Start);
        sc.ime(Ime::Update { text: "にほ".into(), cursor: 2 });
        build(&mut sc, &mut s);
        sc.ime(Ime::Update { text: String::new(), cursor: 0 });
        sc.ime(Ime::End);
        let list = build(&mut sc, &mut s);
        assert_eq!(s, "world 日本語");
        assert!(underlines(&list, r).is_empty(), "a cancel leaves no underline");
    });
}

#[test]
fn a_number_field_takes_no_composition() {
    both(|t| {
        let mut sc = Scene::new(t);
        let mut v = 1.0;
        let mut id = None;
        sc.frame(|ui| id = Some(number_row(ui, &mut v)));
        let r = sc.rect(id.unwrap());
        sc.click(centre(r), 1);
        sc.frame(|ui| {
            number_row(ui, &mut v);
        });
        sc.ime(Ime::Start);
        sc.ime(Ime::Update { text: "に".into(), cursor: 1 });
        sc.ime(Ime::Commit { text: "に".into() });
        sc.ime(Ime::End);
        let list = sc.frame(|ui| {
            number_row(ui, &mut v);
        });
        assert!(sc.ui.ime_spot().is_none(), "the input method is off over a number field");
        assert_eq!(v, 1.0, "the number is unchanged");
        assert!(underlines(&list, r).is_empty());
        sc.pic(&list).is(r.x + r.w / 2.0, r.y, t.text, "the number field keeps the keyboard");
    });
}

// ---- the scroll area and the list ----

const ROWS: usize = 20;
const BOX_H: f32 = 200.0;
const COL_W: f32 = 300.0;

/// A scroll box of `ROWS` list rows, choosing, with `pressed` rows chosen. Answers the box's id, its range and
/// the rows' ids.
fn list_scene(ui: &mut Ui, y: &mut f32, pressed: &[usize]) -> (Id, f32, Vec<Id>) {
    let mut out = None;
    ui.node("col", Style { column: true, w: Dim::Px(COL_W), ..at(20.0, 20.0) }, |ui| {
        let style = Style { h: Dim::Px(BOX_H), grow: 0.0, basis: Dim::Auto, ..scroll_style() };
        let mut rows = Vec::new();
        let r = ui.scroll("list", y, style, ScrollOpts::LIST, |ui| {
            for i in 0..ROWS {
                let row = ListRow { swatch: swatch(i), name: "Biome", width: "350 blocks", share: "1.0%" };
                rows.push(ui.list_row(&format!("row{i}"), &row, RowOpts { pressed: pressed.contains(&i), choosing: true, ..RowOpts::default() }).id);
            }
        });
        out = Some((r.id, r.max, rows));
    });
    out.unwrap()
}

fn swatch(i: usize) -> Color {
    Color::hex(0x3a6ea5 + i as u32 * 0x040404)
}

/// The box and its rows after the gutter has come (the second frame) and the offset is `at` of the range.
fn settled(sc: &mut Scene, y: &mut f32, pressed: &[usize], at: f32) -> (Id, f32, Vec<Id>) {
    sc.frame(|ui| {
        list_scene(ui, y, pressed);
    });
    let mut got = None;
    sc.frame(|ui| got = Some(list_scene(ui, y, pressed)));
    let (id, max, rows) = got.unwrap();
    *y = (max * at).round();
    (id, max, rows)
}

#[test]
fn the_scrollbar_has_a_thin_track_a_thumb_that_follows_the_offset_and_brightens_under_the_pointer() {
    both(|t| {
        let mut sc = Scene::new(t);
        let mut y = 0.0f32;
        let (id, max, rows) = settled(&mut sc, &mut y, &[], 0.5);
        assert!(max > 0.0, "twenty rows overflow a box of {BOX_H}");
        let _ = rows;
        let list = sc.frame(|ui| {
            list_scene(ui, &mut y, &[]);
        });
        let view = sc.rect(id);
        let pic = sc.pic(&list);
        let gx = view.x + view.w - GUTTER;
        // The thumb is a run of THUMB_W columns of the muted colour at the track's middle; find it there.
        let mid = view.y + view.h / 2.0;
        let is = |p: &Pic, px: f32, py: f32, c: Color| {
            let w = [c.r, c.g, c.b].map(|v| (v * 255.0).round() as i32);
            p.at(px, py).iter().zip(w).all(|(a, b)| (*a as i32 - b).abs() <= 1)
        };
        let muted: Vec<f32> = (0..GUTTER as usize).map(|i| gx + i as f32).filter(|px| is(&pic, *px, mid, t.muted)).collect();
        assert_eq!(muted.len(), THUMB_W as usize, "the thumb is {THUMB_W} px of the muted colour: {muted:?}");
        assert!(muted.windows(2).all(|w| w[1] - w[0] == 1.0), "the thumb is one run of columns");
        // The 1 px track runs in the thumb's middle column: the line colour above the thumb, ground beside it.
        let track_x = muted[muted.len() / 2];
        pic.is(track_x, view.y + mere_ui::ARROW + 4.0, t.line, "track above the thumb");
        pic.is(gx, view.y + mere_ui::ARROW + 4.0, t.ground, "gutter left of the track");
        // The pointer on the thumb: the thumb takes the text colour.
        sc.pointer(Vec2::new(muted[0], mid));
        sc.frame(|ui| {
            list_scene(ui, &mut y, &[]);
        });
        let list = sc.frame(|ui| {
            list_scene(ui, &mut y, &[]);
        });
        let pic = sc.pic(&list);
        assert!((0..THUMB_W as usize).all(|i| is(&pic, muted[0] + i as f32, mid, t.text)), "the thumb is not in the text colour under the pointer");
    });
}

#[test]
fn a_list_without_overflow_has_no_scrollbar() {
    both(|t| {
        let mut sc = Scene::new(t);
        let mut y = 0.0f32;
        let mut got = None;
        for _ in 0..2 {
            sc.frame(|ui| {
                ui.node("col", Style { column: true, w: Dim::Px(COL_W), ..at(20.0, 20.0) }, |ui| {
                    let style = Style { h: Dim::Px(BOX_H), grow: 0.0, basis: Dim::Auto, ..scroll_style() };
                    got = Some(ui.scroll("list", &mut y, style, ScrollOpts::LIST, |ui| ui.label("Item", mere_ui::Tone::Text)));
                });
            });
        }
        let r = got.unwrap();
        assert!(!r.overflow && r.max == 0.0);
        let list = sc.frame(|ui| {
            ui.node("col", Style { column: true, w: Dim::Px(COL_W), ..at(20.0, 20.0) }, |ui| {
                let style = Style { h: Dim::Px(BOX_H), grow: 0.0, basis: Dim::Auto, ..scroll_style() };
                ui.scroll("list", &mut y, style, ScrollOpts::LIST, |ui| ui.label("Item", mere_ui::Tone::Text));
            });
        });
        let view = sc.rect(r.id);
        let pic = sc.pic(&list);
        for dx in 0..GUTTER as usize {
            pic.is(view.x + view.w - GUTTER + dx as f32, view.y + view.h / 2.0, t.ground, "gutter of a list that fits");
        }
    });
}

#[test]
fn a_chosen_row_keeps_its_swatch_the_others_are_set_back_and_the_hovered_one_is_lit_and_underlined() {
    both(|t| {
        let mut sc = Scene::new(t);
        let mut y = 0.0f32;
        let pressed = [5];
        let (_, _, rows) = settled(&mut sc, &mut y, &pressed, 0.0);
        let rects: Vec<Rect> = rows.iter().take(8).map(|id| sc.rect(*id)).collect();
        // Hover row 3 and read the frame after it.
        sc.pointer(centre(rects[3]));
        sc.frame(|ui| {
            list_scene(ui, &mut y, &pressed);
        });
        let list = sc.frame(|ui| {
            list_scene(ui, &mut y, &pressed);
        });
        let pic = sc.pic(&list);
        // The swatch is SWATCH (12) wide and centred in the row's height; sample its middle.
        let probe = |r: Rect| (r.x + mere_ui::tokens::SPACE_4 + mere_ui::tokens::SWATCH / 2.0, r.y + r.h / 2.0);
        let (px, py) = probe(rects[5]);
        pic.is(px, py, swatch(5), "the chosen row's swatch is at full strength");
        let (px, py) = probe(rects[1]);
        pic.is(px, py, t.faded(swatch(1), FADE_DIM), "an unchosen row's swatch is set back");
        let (px, py) = probe(rects[3]);
        pic.is(px, py, t.faded(swatch(3), FADE_LIT), "the hovered row's swatch is lit");
        // Its name is underlined with a 1 px line in the lit text colour; no other row has one.
        let lit = t.faded(t.text, FADE_LIT);
        let lines_in = |r: Rect| list.cmds.iter().filter(|c| matches!(c, Cmd::Fill { rect, color } if rect.h == 1.0 && *color == lit && rect.y >= r.y && rect.y < r.y + r.h)).count();
        assert_eq!(lines_in(rects[3]), 1, "the hovered row underlines its name");
        assert_eq!(lines_in(rects[1]), 0, "a row under no pointer has no underline");
    });
}

// ---- selectors, selection rows, menu ----

const SPACE: Event = Event::Char { ch: ' ' };

/// The selector of a labelled selector or of a selection row: `MARK_SIZE` on a side, at the row's left padding and `drop`
/// below its top.
fn square(r: Rect, pad_x: f32, drop: f32) -> Rect {
    Rect::new(r.x + pad_x, r.y + drop, MARK_SIZE, MARK_SIZE)
}

#[test]
fn a_multiple_selector_reports_the_press_its_caller_flips_it_it_lights_under_the_pointer_and_does_nothing_when_disabled() {
    both(|t| {
        for disabled in [false, true] {
            let mut sc = Scene::new(t);
            let mut v = false;
            let build = |sc: &mut Scene, v: &mut bool| {
                let mut id = None;
                let list = sc.frame(|ui| {
                    ui.node("at", at(20.0, 20.0), |ui| {
                        let r = ui.selector("c", "Option", Selector::Multiple, *v, SelectorOpts { disabled });
                        // The caller's part: a press flips it.
                        if r.clicked {
                            *v = !*v;
                        }
                        id = Some(r.id);
                    });
                });
                (list, id.unwrap())
            };
            let (_, id) = build(&mut sc, &mut v);
            let r = sc.rect(id);
            let build = |sc: &mut Scene, v: &mut bool| build(sc, v).0;
            // The selector is centred in the compact control's height.
            let sq = square(r, 0.0, ((r.h - MARK_SIZE) / 2.0).floor());
            let list = build(&mut sc, &mut v);
            let edge = if disabled { t.faded(t.edge, FADE_DISABLED) } else { t.edge };
            sc.pic(&list).is(sq.x, sq.y + 6.0, edge, "the resting frame");
            sc.pic(&list).is(sq.x + 6.0, sq.y + 6.0, t.ground, "no check");
            sc.pointer(centre(r));
            let list = build(&mut sc, &mut v);
            sc.pic(&list).is(sq.x, sq.y + 6.0, if disabled { edge } else { t.text }, "the frame under the pointer");
            sc.click(centre(r), 1);
            build(&mut sc, &mut v);
            assert_eq!(v, !disabled, "a press asks and its caller checks it, unless it is disabled");
            assert_eq!(sc.ui.want_redraw(), !disabled, "the caller's change asks for one more frame");
            let list = build(&mut sc, &mut v);
            if !disabled {
                sc.pic(&list).is(sq.x + 6.0, sq.y + 6.0, t.text, "the check, in the next frame");
                sc.click(centre(r), 1);
                build(&mut sc, &mut v);
                assert!(!v, "a second press unchecks it");
            }
        }
    });
}

#[test]
fn a_single_selector_reports_the_press_and_shows_the_value_its_caller_gives() {
    both(|t| {
        for disabled in [false, true] {
            let mut sc = Scene::new(t);
            let mut selected = false;
            let build = |sc: &mut Scene, selected: &mut bool| {
                let mut resp = None;
                let list = sc.frame(|ui| {
                    ui.node("at", at(20.0, 20.0), |ui| resp = Some(ui.selector("r", "Option", Selector::Single, *selected, SelectorOpts { disabled })));
                });
                let resp = resp.unwrap();
                // The caller's part: a press selects this one.
                if resp.clicked {
                    *selected = true;
                }
                (list, resp)
            };
            let (_, resp) = build(&mut sc, &mut selected);
            let r = sc.rect(resp.id);
            let sq = square(r, 0.0, ((r.h - MARK_SIZE) / 2.0).floor());
            let (list, _) = build(&mut sc, &mut selected);
            let edge = if disabled { t.faded(t.edge, FADE_DISABLED) } else { t.edge };
            let pic = sc.pic(&list);
            pic.is(sq.x, sq.y + 5.0, edge, "the ring's left side");
            pic.is(sq.x, sq.y, t.ground, "a round ring leaves its corner empty");
            pic.is(sq.x + 6.0, sq.y + 6.0, t.ground, "no dot");
            sc.click(centre(r), 1);
            let (_, resp) = build(&mut sc, &mut selected);
            assert_eq!(resp.clicked, !disabled, "a press is reported, unless it is disabled");
            assert_eq!(sc.ui.want_redraw(), !disabled, "the caller's change asks for one more frame");
            let (list, _) = build(&mut sc, &mut selected);
            if !disabled {
                let pic = sc.pic(&list);
                pic.is(sq.x + 6.0, sq.y + 6.0, t.text, "the dot of the selected one");
                pic.is(sq.x, sq.y + 5.0, t.text, "its ring in the text colour");
                // A press on a selected single selector asks again; it never unselects by itself.
                sc.click(centre(r), 1);
                let (_, resp) = build(&mut sc, &mut selected);
                assert!(resp.clicked && selected, "a second press is reported and the value stays the caller's");
            }
        }
    });
}

/// One selection row in a column 300 wide at (20, 20); a press or Space flips `v`, as a caller of a multiple choice does.
fn select_row_at(ui: &mut Ui, row: SelectionRow, v: &mut bool) -> Id {
    let mut id = None;
    ui.node("col", Style { column: true, w: Dim::Px(300.0), ..at(20.0, 20.0) }, |ui| {
        let r = ui.selection_row("o", SelectionRow { selected: *v, ..row });
        if r.clicked {
            *v = !*v;
        }
        id = Some(r.id);
    });
    id.unwrap()
}

#[test]
fn a_selection_row_takes_the_press_on_its_whole_width_and_space_once_focused() {
    both(|t| {
        let row = SelectionRow { label: "Reports", detail: "Archive", detail_tail: r"C:\Code\archive\2024\reports", selector: Selector::Multiple, ..SelectionRow::default() };
        let mut sc = Scene::new(t);
        let mut v = false;
        let id = {
            let mut id = None;
            sc.frame(|ui| id = Some(select_row_at(ui, row, &mut v)));
            id.unwrap()
        };
        let r = sc.rect(id);
        assert_eq!(r.h, 2.0 * INSET_TIGHT + 18.0 + 16.0, "two lines on whole pixels");
        // Space does nothing before the row has the focus.
        sc.ui.event(&SPACE);
        sc.frame(|ui| {
            select_row_at(ui, row, &mut v);
        });
        assert!(!v, "Space reaches no row without the focus");
        // A press at the far right of the row, past its text, asks for it and gives it the focus.
        sc.click(Vec2::new(r.x + r.w - 2.0, r.y + r.h - 3.0), 1);
        sc.frame(|ui| {
            select_row_at(ui, row, &mut v);
        });
        assert!(v, "the whole row takes the press");
        assert!(sc.ui.want_redraw(), "the caller's change asks for one more frame");
        assert_eq!(sc.ui.focused(), Some(id), "the pressed row has the focus");
        let list = sc.frame(|ui| {
            select_row_at(ui, row, &mut v);
        });
        let pic = sc.pic(&list);
        pic.is(r.x + r.w - 4.0, r.y + 2.0, t.select, "the focused row is filled with the selection colour");
        let sq = square(r, INSET, INSET_TIGHT + 4.0);
        pic.is(sq.x + 6.0, sq.y + 6.0, t.text, "the check");
        // Space asks again, twice.
        sc.ui.event(&SPACE);
        sc.frame(|ui| {
            select_row_at(ui, row, &mut v);
        });
        assert!(!v, "Space on the focused row is a press");
        sc.ui.event(&SPACE);
        sc.frame(|ui| {
            select_row_at(ui, row, &mut v);
        });
        assert!(v, "and again");
        // A press elsewhere takes the focus away.
        sc.click(Vec2::new(380.0, 280.0), 1);
        sc.frame(|ui| {
            select_row_at(ui, row, &mut v);
        });
        assert_eq!(sc.ui.focused(), None, "a press outside the row takes its focus");

        // Disabled: no press, no focus, no Space.
        let off = SelectionRow { disabled: true, ..row };
        let mut sc = Scene::new(t);
        let mut v = false;
        sc.frame(|ui| {
            select_row_at(ui, off, &mut v);
        });
        sc.click(centre(r), 1);
        sc.ui.event(&SPACE);
        sc.frame(|ui| {
            select_row_at(ui, off, &mut v);
        });
        assert!(!v && sc.ui.focused().is_none(), "a disabled row takes no press and no focus");
    });
}

/// The texts painted inside `r`.
fn texts_in(list: &DrawList, r: Rect) -> Vec<String> {
    list.cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Text { at, text, .. } if r.contains(*at) => Some(text.clone()),
            _ => None,
        })
        .collect()
}

#[test]
fn a_selection_rows_label_is_cut_at_its_end_and_its_detail_tail_at_its_start() {
    let tail = r"C:\Code\archive\2024\reports\quarterly\final versions\signed";
    let row = SelectionRow { label: "Quarterly reports with every appendix and the signed copies", detail: "Archive", detail_tail: tail, selector: Selector::Multiple, ..SelectionRow::default() };
    let mut sc = Scene::new(Theme::dark());
    let mut v = false;
    let mut id = None;
    sc.frame(|ui| id = Some(select_row_at(ui, row, &mut v)));
    let list = sc.frame(|ui| {
        select_row_at(ui, row, &mut v);
    });
    let texts = texts_in(&list, sc.rect(id.unwrap()));
    let label = texts.iter().find(|s| s.starts_with("Quarterly")).expect("the label is painted");
    assert!(label.ends_with('\u{2026}') && label.len() < row.label.len(), "the label ends in an ellipsis: {label:?}");
    assert!(texts.iter().any(|s| s == "Archive \u{b7} "), "the detail is whole: {texts:?}");
    let cut = texts.iter().find(|s| s.starts_with('\u{2026}')).expect("the tail is cut at its start");
    assert!(cut.ends_with("versions\\signed") && cut.len() < tail.len(), "the tail keeps its end: {cut:?}");
}

#[test]
fn a_single_selection_row_with_a_detail_line_reports_its_press_and_paints_its_detail() {
    both(|t| {
        let row = SelectionRow { label: "Weekly", detail: "Archive", detail_tail: r"C:\Code\archive\weekly", selector: Selector::Single, ..SelectionRow::default() };
        let mut sc = Scene::new(t);
        let mut v = false;
        let mut id = None;
        sc.frame(|ui| id = Some(select_row_at(ui, row, &mut v)));
        let r = sc.rect(id.unwrap());
        assert_eq!(r.h, 2.0 * INSET_TIGHT + 18.0 + 16.0, "two lines on whole pixels");
        // A press on the detail line, under the label, is the row's.
        sc.click(Vec2::new(r.x + INSET + MARK_SIZE + 20.0, r.y + r.h - INSET_TIGHT - 4.0), 1);
        sc.frame(|ui| {
            select_row_at(ui, row, &mut v);
        });
        assert!(v, "the press is reported and its caller selects the row");
        sc.click(Vec2::new(380.0, 280.0), 1);
        let list = sc.frame(|ui| {
            select_row_at(ui, row, &mut v);
        });
        let texts = texts_in(&list, r);
        assert!(texts.iter().any(|s| s == "Archive \u{b7} ") && texts.iter().any(|s| s == r"C:\Code\archive\weekly"), "the detail is painted: {texts:?}");
        let at = |s: &str| list.cmds.iter().find_map(|c| if let Cmd::Text { at, text, .. } = c { (text == s).then_some(*at) } else { None }).unwrap();
        let (label, detail) = (at("Weekly"), at("Archive \u{b7} "));
        assert!(detail.x == label.x && detail.y > label.y, "the detail sits under the label");
        let sq = square(r, INSET, INSET_TIGHT + 4.0);
        let pic = sc.pic(&list);
        pic.is(sq.x + 6.0, sq.y + 6.0, t.text, "the selected row's dot");
        pic.is(sq.x, sq.y, t.ground, "a round selector, with empty corners");
    });
}

/// The two kinds of choice a menu's selection rows serve.
#[derive(Copy, Clone, PartialEq)]
enum Kind {
    /// Several, with multiple selectors.
    Several,
    /// One, with single selectors; the list closes on the pick.
    One,
}

/// The corner of a panel: a menu hung above its line, which sits at (20, 220) and is 240 wide, holding two
/// selection rows, a separator and an action; and a button at (300, 20), away from both. Its caller applies the presses as
/// its kind wants.
struct Corner {
    open: bool,
    selected: [bool; 2],
    disabled: bool,
    kind: Kind,
}

impl Corner {
    fn new(kind: Kind) -> Corner {
        Corner { open: false, selected: [false; 2], disabled: false, kind }
    }
}

#[derive(Default)]
struct CornerOut {
    line: Option<Id>,
    list: Option<Id>,
    rows: Vec<Id>,
    action: bool,
    enter: bool,
    opened: bool,
    closed: bool,
    button: bool,
}

fn corner(ui: &mut Ui, c: &mut Corner) -> CornerOut {
    let mut out = CornerOut::default();
    ui.node("panel", Style { column: true, w: Dim::Px(240.0), ..at(20.0, 220.0) }, |ui| {
        let opts = MenuOpts { up: true, disabled: c.disabled, ..MenuOpts::default() };
        let kind = c.kind;
        let selector = match kind {
            Kind::Several => Selector::Multiple,
            Kind::One => Selector::Single,
        };
        let selected = c.selected;
        let mut asked = None;
        let mut rows = Vec::new();
        let mut action = false;
        let r = ui.menu("dd", Trigger::Line("Back up: Reports"), &mut c.open, opts, |ui| {
            ui.group("folders", |ui| {
                for (i, label) in ["Reports", "Notes"].into_iter().enumerate() {
                    let row = SelectionRow { label, detail: "Archive", detail_tail: r"C:\Code\archive\2024", selector, selected: selected[i], disabled: false };
                    let resp = ui.selection_row(&format!("o{i}"), row);
                    rows.push(resp.id);
                    if resp.clicked {
                        asked = Some(i);
                    }
                }
            });
            ui.group("more", |ui| {
                let a = ui.action_row("browse", "Browse\u{2026}");
                rows.push(a.id);
                action = a.clicked;
            });
        });
        if let Some(i) = asked {
            match kind {
                Kind::Several => c.selected[i] = !c.selected[i],
                Kind::One => {
                    c.selected = [i == 0, i == 1];
                    c.open = false;
                }
            }
        }
        out = CornerOut { line: Some(r.line.id), list: r.list, rows, action, enter: r.enter, opened: r.opened, closed: r.closed, button: false };
    });
    ui.node("else", at(300.0, 20.0), |ui| out.button = ui.action("b", "Other", ActionLook::Plain).clicked);
    out
}

/// A corner built twice so that every widget has a rect, then opened by a press on its line.
fn opened_corner(t: Theme, kind: Kind) -> (Scene, Corner, CornerOut) {
    let mut sc = Scene::new(t);
    let mut c = Corner::new(kind);
    sc.frame(|ui| {
        corner(ui, &mut c);
    });
    let mut out = CornerOut::default();
    sc.frame(|ui| out = corner(ui, &mut c));
    let line = sc.rect(out.line.unwrap());
    sc.click(centre(line), 1);
    sc.frame(|ui| out = corner(ui, &mut c));
    assert!(c.open && out.opened, "a press on the line opens the list");
    sc.frame(|ui| out = corner(ui, &mut c));
    (sc, c, out)
}

#[test]
fn the_menu_opens_above_its_line_as_wide_as_it_holds_every_row_and_stays_open_while_rows_are_checked() {
    both(|t| {
        let (mut sc, mut c, mut out) = opened_corner(t, Kind::Several);
        let line = sc.rect(out.line.unwrap());
        let list = sc.rect(out.list.expect("the list is built while open"));
        assert_eq!((list.x, list.w), (line.x, line.w), "the list has exactly the line's width");
        assert_eq!(list.y + list.h + GAP_TIGHT, line.y, "the list ends 4 px above the line");
        // No scrolling: the rows, the separator and the action follow one another inside the frame, nothing cut.
        let rows: Vec<Rect> = out.rows.iter().map(|id| sc.rect(*id)).collect();
        assert_eq!(rows[0].y, list.y + FRAME + INSET_TIGHT, "the first row starts under the frame and the padding");
        assert_eq!(rows[2].y + rows[2].h, list.y + list.h - FRAME - INSET_TIGHT, "the action ends at the padding: nothing is hidden");
        assert!(rows.iter().all(|r| r.x == list.x + FRAME && r.w == list.w - 2.0 * FRAME), "every row spans the list inside its frame");
        // The first row has the focus when the list opens.
        assert_eq!(sc.ui.focused(), Some(out.rows[0]), "the first row takes the focus on opening");
        // The action row leaves the selectors' column empty: its text starts where the labels do.
        let painted = sc.frame(|ui| out = corner(ui, &mut c));
        let at = |s: &str| painted.cmds.iter().find_map(|c| if let Cmd::Text { at, text, .. } = c { (text == s).then_some(at.x) } else { None });
        assert!(at("Notes").is_some(), "the label is painted");
        assert_eq!(at("Browse\u{2026}"), at("Notes"), "the action's text lines up with the labels");
        // Checking rows leaves the list open.
        sc.click(centre(rows[1]), 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        sc.click(centre(rows[0]), 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        let pic = {
            let list = sc.frame(|ui| out = corner(ui, &mut c));
            sc.pic(&list)
        };
        assert_eq!(c.selected, [true, true], "both rows checked");
        assert!(c.open && out.list.is_some(), "the list stays open while rows are checked");
        let sq = square(rows[1], INSET, INSET_TIGHT + 4.0);
        pic.is(sq.x + 6.0, sq.y + 6.0, t.text, "the second row's check");
        // Unchecking.
        sc.click(centre(rows[1]), 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert_eq!(c.selected, [true, false], "a second press unchecks");
        // The action is reported and the list stays open.
        sc.click(centre(rows[2]), 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(out.action && c.open, "the action row reports its press, the list stays open");
    });
}

#[test]
fn a_single_choice_selects_one_row_and_its_caller_closes_the_list() {
    both(|t| {
        let (mut sc, mut c, mut out) = opened_corner(t, Kind::One);
        let rows: Vec<Rect> = out.rows.iter().map(|id| sc.rect(*id)).collect();
        let sq = square(rows[1], INSET, INSET_TIGHT + 4.0);
        let pic = {
            let list = sc.frame(|ui| out = corner(ui, &mut c));
            sc.pic(&list)
        };
        pic.is(sq.x, sq.y + 5.0, t.edge, "a round selector, its ring in the edge colour");
        pic.is(sq.x, sq.y, t.ground, "with empty corners");
        sc.click(centre(rows[1]), 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert_eq!(c.selected, [false, true], "the pressed row is the one selected");
        assert!(!c.open, "the caller closed the list on the pick");
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(out.closed && out.list.is_none(), "the list is reported closed");
        assert_eq!(sc.ui.focused(), out.line, "the line has the focus back");
        // Opened again, the dot is on the second row, and the first row's press moves it.
        sc.ui.event(&SPACE);
        sc.frame(|ui| out = corner(ui, &mut c));
        let pic = {
            let list = sc.frame(|ui| out = corner(ui, &mut c));
            sc.pic(&list)
        };
        pic.is(sq.x + 6.0, sq.y + 6.0, t.text, "the selected row's dot");
        sc.ui.event(&SPACE);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert_eq!(c.selected, [true, false], "Space on the focused first row selects it alone");
    });
}

#[test]
fn up_and_down_move_the_focus_through_the_open_list_and_open_the_closed_line() {
    both(|t| {
        let (mut sc, mut c, mut out) = opened_corner(t, Kind::Several);
        assert_eq!(sc.ui.focused(), Some(out.rows[0]));
        sc.key(Key::Down, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert_eq!(sc.ui.focused(), Some(out.rows[1]), "Down moves to the next row");
        assert!(sc.ui.want_redraw(), "the moved focus asks for one more frame");
        sc.key(Key::Down, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert_eq!(sc.ui.focused(), Some(out.rows[2]), "past the separator to the action");
        sc.key(Key::Down, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert_eq!(sc.ui.focused(), Some(out.rows[2]), "Down stops at the last row");
        sc.key(Key::Up, NONE, 2);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert_eq!(sc.ui.focused(), Some(out.rows[1]), "one step a frame: two Ups in one frame move once");
        sc.key(Key::Up, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        sc.key(Key::Up, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert_eq!(sc.ui.focused(), Some(out.rows[0]), "Up stops at the first row");
        let list = sc.frame(|ui| out = corner(ui, &mut c));
        let r0 = sc.rect(out.rows[0]);
        sc.pic(&list).is(r0.x + r0.w - 4.0, r0.y + 2.0, t.select, "the focused row is filled");
        assert_eq!(c.selected, [false, false], "moving the focus chooses nothing");
        // Closed, Down on the focused line opens the list on its first row, Up on its last.
        sc.key(Key::Escape, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(!c.open && sc.ui.focused() == out.line);
        sc.key(Key::Down, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(c.open && out.opened, "Down opens the list");
        assert_eq!(sc.ui.focused(), Some(out.rows[0]), "on its first row");
        sc.key(Key::Escape, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        sc.key(Key::Up, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(c.open && out.opened, "Up opens the list");
        assert_eq!(sc.ui.focused(), Some(out.rows[2]), "on its last row");
        // Disabled rows are skipped: none here, but the arrows never leave the list.
        sc.key(Key::Down, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert_eq!(sc.ui.focused(), Some(out.rows[2]));
        assert!(!out.button, "nothing outside the list took the keys");
    });
}

#[test]
fn a_menu_its_caller_closes_gives_the_focus_back_to_its_line() {
    both(|t| {
        let (mut sc, mut c, mut out) = opened_corner(t, Kind::Several);
        // Space on the action row, reached with Tab, as a keyboard would open a dialog from it.
        sc.key(Key::Tab, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        sc.key(Key::Tab, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert_eq!(sc.ui.focused(), Some(out.rows[2]), "the action row has the focus");
        sc.ui.event(&SPACE);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(out.action, "Space runs the action");
        c.open = false;
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(out.closed && out.list.is_none(), "the list the caller closed is reported closed");
        assert_eq!(sc.ui.focused(), out.line, "the line has the focus back");
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(!out.closed, "reported once");
    });
}

#[test]
fn escape_closes_the_menu_and_gives_the_focus_back_to_its_line() {
    both(|t| {
        let (mut sc, mut c, mut out) = opened_corner(t, Kind::Several);
        assert!(sc.ui.menu_open(), "an open menu takes Escape first");
        sc.key(Key::Escape, NONE, 1);
        let list = sc.frame(|ui| out = corner(ui, &mut c));
        assert!(!c.open && out.closed && out.list.is_none(), "Escape closes the list");
        assert_eq!(sc.ui.focused(), out.line, "the line has the focus back");
        assert!(!sc.ui.menu_open(), "nothing open is left for Escape");
        let line = sc.rect(out.line.unwrap());
        sc.pic(&list).is(line.x, line.y + line.h / 2.0, t.text, "the focused line is framed in the text colour");
        // Space on the focused line opens the list again, its first row focused.
        sc.ui.event(&SPACE);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(c.open && out.opened, "Space on the line opens the list");
        assert_eq!(sc.ui.focused(), Some(out.rows[0]), "the first row has the focus");
        // Space now asks for that row.
        sc.ui.event(&SPACE);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert_eq!(c.selected, [true, false], "Space checks the focused row");
        assert!(c.open, "and the list stays open");
    });
}

#[test]
fn a_press_outside_closes_the_menu_reaches_nothing_and_focuses_the_line() {
    both(|t| {
        let (mut sc, mut c, mut out) = opened_corner(t, Kind::Several);
        let button = Vec2::new(310.0, 28.0);
        sc.click(button, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(!c.open && out.closed, "a press outside closes the list");
        assert!(!out.button, "the press reached nothing under it");
        assert_eq!(sc.ui.focused(), out.line, "the line has the focus back");
        // Closed, the same press reaches the button.
        sc.click(button, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(out.button, "with the list closed the button takes the press");
        // A press on the line itself closes an open list too.
        let line = sc.rect(out.line.unwrap());
        sc.click(centre(line), 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(c.open, "opened again");
        sc.frame(|ui| out = corner(ui, &mut c));
        sc.click(centre(line), 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(!c.open && out.closed && sc.ui.focused() == out.line, "a press on the line closes the list and keeps the focus on it");
    });
}

#[test]
fn enter_in_the_menu_is_reported_and_leaves_it_open() {
    both(|t| {
        let (mut sc, mut c, mut out) = opened_corner(t, Kind::Several);
        sc.key(Key::Enter, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(out.enter, "Enter from a row of the list is reported");
        assert!(c.open, "Enter does not close the list: the caller decides");
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(!out.enter, "reported once");
        // Tab moves the focus to the next row, from where Enter is reported too.
        sc.key(Key::Tab, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert_eq!(sc.ui.focused(), Some(out.rows[1]), "Tab walks to the next row");
        sc.key(Key::Enter, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(out.enter, "Enter from the second row is reported");
        // With no focus in the list, Enter is not the list's.
        sc.click(Vec2::new(380.0, 280.0), 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        sc.click(Vec2::new(380.0, 280.0), 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert_eq!(sc.ui.focused(), None);
        sc.key(Key::Enter, NONE, 1);
        sc.frame(|ui| out = corner(ui, &mut c));
        assert!(!out.enter, "Enter elsewhere is not reported");
    });
}

#[test]
fn a_disabled_menu_line_opens_nothing() {
    both(|t| {
        let mut sc = Scene::new(t);
        let mut c = Corner { disabled: true, ..Corner::new(Kind::Several) };
        let mut out = CornerOut::default();
        sc.frame(|ui| out = corner(ui, &mut c));
        let line = sc.rect(out.line.unwrap());
        sc.click(centre(line), 1);
        sc.key(Key::Down, NONE, 1);
        let list = sc.frame(|ui| out = corner(ui, &mut c));
        assert!(!c.open && out.list.is_none() && sc.ui.focused().is_none(), "a disabled line opens nothing and takes no focus");
        sc.pic(&list).is(line.x, line.y + line.h / 2.0, t.faded(t.edge, FADE_DISABLED), "its frame is set back");
    });
}

#[test]
fn a_status_sentence_in_the_failure_tone_is_painted_in_amber() {
    both(|t| {
        let mut sc = Scene::new(t);
        let list = sc.frame(|ui| {
            ui.node("s", Style { column: true, w: Dim::Px(200.0), ..at(20.0, 20.0) }, |ui| {
                ui.paragraph("Not saved: the file is in use elsewhere.", TextLook::small(Tone::Warn));
            });
        });
        let colors: Vec<Color> = list.cmds.iter().filter_map(|c| if let Cmd::Text { color, .. } = c { Some(*color) } else { None }).collect();
        assert!(!colors.is_empty() && colors.iter().all(|c| *c == t.warn), "every line of the sentence is in the warn colour");
        assert_eq!(colors.len(), 2, "it wraps under the control's width");
    });
}
/// Three immediate-selection rows in a column 300 wide at (20, 20), the last one disabled; a press makes the pressed
/// row the selected one, as a caller does. Answers the rows' ids.
fn immediate_rows_at(ui: &mut Ui, selected: &mut usize) -> Vec<Id> {
    let mut ids = Vec::new();
    ui.node("col", Style { column: true, w: Dim::Px(300.0), ..at(20.0, 20.0) }, |ui| {
        for (i, label) in ["Headphones", "Speakers", "Monitor"].into_iter().enumerate() {
            let r = ui.immediate_row(&format!("r{i}"), ImmediateRow { label, selected: i == *selected, disabled: i == 2, ..ImmediateRow::default() });
            if r.clicked {
                *selected = i;
            }
            ids.push(r.id);
        }
    });
    ids
}

#[test]
fn an_immediate_row_applies_on_its_press_and_the_selected_one_is_lit_and_marked() {
    both(|t| {
        let mut sc = Scene::new(t);
        let mut selected = 0;
        let mut ids = Vec::new();
        sc.frame(|ui| ids = immediate_rows_at(ui, &mut selected));
        let rows: Vec<Rect> = ids.iter().map(|&id| sc.rect(id)).collect();
        assert_eq!(rows[0].h, 2.0 * INSET_TIGHT + 18.0, "one line");
        // The selected row is lit with the tint and carries the indicator; the others have neither.
        let list = sc.frame(|ui| {
            immediate_rows_at(ui, &mut selected);
        });
        let pic = sc.pic(&list);
        let mark = |r: Rect| Vec2::new(r.x + INSET + 1.0, r.y + r.h / 2.0);
        pic.is(rows[0].x + rows[0].w - 2.0, rows[0].y + 2.0, t.tint(), "the selected row is lit");
        let m = mark(rows[0]);
        pic.is(m.x, m.y, t.text, "its indicator");
        pic.is(rows[1].x + rows[1].w - 2.0, rows[1].y + 2.0, t.ground, "an unselected row is not");
        let m = mark(rows[1]);
        pic.is(m.x, m.y, t.ground, "and has no indicator");
        // A press on the second row applies it at once.
        sc.click(Vec2::new(rows[1].x + rows[1].w - 4.0, rows[1].y + 4.0), 1);
        sc.frame(|ui| {
            immediate_rows_at(ui, &mut selected);
        });
        assert_eq!(selected, 1, "the press selects, nothing to validate");
        assert_eq!(sc.ui.focused(), Some(ids[1]), "and gives the row the focus");
        // Space on the focused row asks for it again; it stays selected.
        sc.ui.event(&SPACE);
        sc.frame(|ui| {
            immediate_rows_at(ui, &mut selected);
        });
        assert_eq!(selected, 1);
        // The disabled row takes no press.
        sc.click(centre(rows[2]), 1);
        sc.frame(|ui| {
            immediate_rows_at(ui, &mut selected);
        });
        assert_eq!(selected, 1, "a disabled row takes no press");
        // Away from the pointer and the focus, the newly selected row is lit and marked.
        sc.ui.event(&Event::PointerMoved { pos: Vec2::new(380.0, 280.0) });
        let list = sc.frame(|ui| {
            immediate_rows_at(ui, &mut selected);
        });
        let pic = sc.pic(&list);
        assert_eq!(sc.ui.focused(), None, "the press on the disabled row took the focus away");
        let m = mark(rows[1]);
        pic.is(m.x, m.y, t.text, "the indicator moved with the selection");
        pic.is(rows[0].x + rows[0].w - 2.0, rows[0].y + 2.0, t.ground, "the row it left is no longer lit");
    });
}

#[test]
fn a_group_parts_itself_from_the_group_it_follows_and_from_nothing_else() {
    both(|t| {
        let mut sc = Scene::new(t);
        let mut ids = Vec::new();
        let build = |ui: &mut Ui, ids: &mut Vec<Id>| {
            ids.clear();
            ui.node("col", Style { column: true, w: Dim::Px(300.0), ..at(20.0, 20.0) }, |ui| {
                ids.push(ui.group("a", |ui| {
                    ui.selection_row("o", SelectionRow { label: "Reports", ..SelectionRow::default() });
                }));
                ids.push(ui.group("b", |ui| {
                    ui.action_row("x", "Browse\u{2026}");
                }));
                ids.push(ui.titled_group("c", "View", |_| {}, |ui| {
                    ui.selection_row("o", SelectionRow { label: "Grid", ..SelectionRow::default() });
                }).group);
            });
        };
        sc.frame(|ui| build(ui, &mut ids));
        let list = sc.frame(|ui| build(ui, &mut ids));
        let [a, b, c] = [0, 1, 2].map(|i| sc.rect(ids[i]));
        assert_eq!(a.y, 20.0, "nothing above the first group");
        assert_eq!(b.y - (a.y + a.h), 2.0 * INSET_TIGHT + FRAME, "a separator between two groups, inset-tight above and below");
        let pic = sc.pic(&list);
        let rule_y = a.y + a.h + INSET_TIGHT;
        pic.is(a.x + INSET + 2.0, rule_y, t.line, "the separator, in the line colour");
        pic.is(a.x + 2.0, rule_y, t.ground, "inset as the rows' texts are");
        assert_eq!(c.y, b.y + b.h, "a titled group needs no separator above it");
        // Its title stands gap-wide below the group it follows.
        let title = texts_in(&list, Rect::new(c.x, c.y, c.w, mere_ui::tokens::GAP_WIDE + 18.0));
        assert_eq!(title.concat(), "VIEW", "the title, in capitals (drawn letter by letter, it is tracked), gap-wide down");
    });
}

#[test]
fn a_value_row_shows_its_mark_under_the_pointer_and_reports_a_press_on_it() {
    both(|t| {
        let mut sc = Scene::new(t);
        let mut v = 10.0;
        let mut out = None;
        let build = |sc: &mut Scene, v: &mut f64, out: &mut Option<mere_ui::ValueResp>| {
            sc.frame(|ui| {
                ui.node("col", Style { column: true, w: Dim::Px(280.0), ..at(20.0, 20.0) }, |ui| {
                    let row = mere_ui::ValueRow { label: "Hill height", note: "", mark: "?", width: 280.0, control_w: 64.0, gutter: 0.0 };
                    *out = Some(ui.value_row("h", row, None, |ui| {
                        ui.number("field", v, NumberSpec { min: 0.0, max: 100.0, step: 1.0 });
                    }));
                });
            })
        };
        build(&mut sc, &mut v, &mut out);
        let list = build(&mut sc, &mut v, &mut out);
        let r = out.unwrap();
        assert!(texts_in(&list, sc.rect(r.row)).iter().all(|s| s != "?"), "no mark at rest");
        sc.ui.event(&Event::PointerMoved { pos: centre(sc.rect(r.label)) });
        build(&mut sc, &mut v, &mut out);
        let list = build(&mut sc, &mut v, &mut out);
        assert!(texts_in(&list, sc.rect(r.row)).iter().any(|s| s == "?"), "the mark shows while the pointer is on the row");
        let mark = sc.rect(out.unwrap().mark.id);
        sc.click(centre(mark), 1);
        build(&mut sc, &mut v, &mut out);
        assert!(out.unwrap().mark.clicked, "a press on the mark is reported");
        assert_eq!(sc.rect(out.unwrap().row).w, 280.0);
    });
}

#[test]
fn a_split_grip_reports_its_press_and_a_double_press_resets() {
    both(|t| {
        let mut sc = Scene::new(t);
        let mut g = None;
        let build = |sc: &mut Scene, g: &mut Option<mere_ui::GripResp>| {
            sc.frame(|ui| {
                ui.node("row", Style { h: Dim::Px(100.0), ..at(20.0, 20.0) }, |ui| *g = Some(ui.split_grip("gap", 28.0)));
            })
        };
        build(&mut sc, &mut g);
        build(&mut sc, &mut g);
        let r = sc.rect(g.unwrap().resp.id);
        assert_eq!((r.w, r.h), (mere_ui::SPLIT_GRIP_W, 100.0), "as tall as what holds it");
        assert_eq!(r.x, 20.0 + (28.0 - mere_ui::SPLIT_GRIP_W) / 2.0, "in the middle of its gap");
        sc.ui.event(&Event::PointerMoved { pos: centre(r) });
        let list = build(&mut sc, &mut g);
        sc.pic(&list).is(r.x + (r.w / 2.0).floor(), r.y + 50.0, t.muted, "the line under the pointer");
        sc.ui.event(&Event::PointerDown { pos: centre(r), button: Button::Left, clicks: 2 });
        build(&mut sc, &mut g);
        assert!(g.unwrap().resp.pressed && g.unwrap().reset, "a double press asks for the natural width");
    });
}

// ---- the split action ----

#[derive(Default)]
struct SplitOut {
    word: Option<Id>,
    chevron: Option<Id>,
    list: Option<Id>,
    clicked: bool,
}

/// A split action at (20, 200), 200 wide, its list opening above it.
fn split(ui: &mut Ui, open: &mut bool, opts: SplitOpts) -> SplitOut {
    let mut out = SplitOut::default();
    ui.node("w", Style { w: Dim::Px(200.0), ..at(20.0, 200.0) }, |ui| {
        let r = ui.split_action("g", "Generate", ActionLook::Primary, open, SplitOpts { up: true, ..opts }, |ui| {
            ui.group("details", |ui| {
                ui.action_row("a", "64 blocks");
                ui.action_row("b", "32 blocks");
            });
        });
        let w = r.word.expect("a split has its word");
        out.word = Some(w.id);
        out.clicked = w.clicked;
        out.chevron = Some(r.line.id);
        out.list = r.list;
    });
    out
}

#[test]
fn a_split_action_acts_on_its_word_and_opens_its_list_above_from_its_chevron() {
    both(|t| {
        let mut sc = Scene::new(t);
        let (mut open, mut out) = (false, SplitOut::default());
        sc.frame(|ui| out = split(ui, &mut open, SplitOpts::default()));
        let (word, chevron) = (sc.rect(out.word.unwrap()), sc.rect(out.chevron.unwrap()));
        assert!(chevron.x > word.x + word.w - 1.5 && chevron.w < word.w, "a narrow chevron part after the word");
        let list = sc.frame(|ui| out = split(ui, &mut open, SplitOpts::default()));
        sc.pic(&list).is(word.x + 4.0, word.y + 2.0, t.fill, "the word is filled");
        sc.pic(&list).is(chevron.x - 0.5, word.y + 2.0, t.ground, "a 1 px line parts the two");

        sc.click(centre(word), 1);
        sc.frame(|ui| out = split(ui, &mut open, SplitOpts::default()));
        assert!(out.clicked && !open, "the word acts and opens nothing");

        sc.click(centre(chevron), 1);
        sc.frame(|ui| out = split(ui, &mut open, SplitOpts::default()));
        assert!(open && out.list.is_some(), "the chevron opens the list");
        let (list, button) = (sc.rect(out.list.unwrap()), sc.rect(out.word.unwrap()));
        assert!(list.y + list.h <= button.y + 0.01, "above the button, there being no room under it");
        assert!((list.x - button.x).abs() < 1.0 && list.w >= word.w + chevron.w - 1.0, "as wide as the whole button");

        // A press on the word while the list is open acts and closes it.
        sc.frame(|ui| out = split(ui, &mut open, SplitOpts::default()));
        sc.click(centre(word), 1);
        sc.frame(|ui| out = split(ui, &mut open, SplitOpts::default()));
        assert!(out.clicked && !open && out.list.is_none(), "the word acts and shuts the list");
    });
}

#[test]
fn a_split_action_takes_the_keyboard_on_each_part() {
    both(|t| {
        let mut sc = Scene::new(t);
        let (mut open, mut out) = (false, SplitOut::default());
        sc.frame(|ui| out = split(ui, &mut open, SplitOpts::default()));
        sc.click(centre(sc.rect(out.word.unwrap())), 1);
        sc.frame(|ui| out = split(ui, &mut open, SplitOpts::default()));
        assert_eq!(sc.ui.focused(), out.word, "a press gives the word the keyboard");
        sc.key(Key::Enter, NONE, 1);
        sc.frame(|ui| out = split(ui, &mut open, SplitOpts::default()));
        assert!(out.clicked && !open, "Enter on the word acts");
        sc.key(Key::Tab, NONE, 1);
        sc.frame(|ui| out = split(ui, &mut open, SplitOpts::default()));
        assert_eq!(sc.ui.focused(), out.chevron, "then the chevron");
        sc.key(Key::Enter, NONE, 1);
        sc.frame(|ui| out = split(ui, &mut open, SplitOpts::default()));
        assert!(open && !out.clicked, "Enter on the chevron opens the list");
        sc.key(Key::Escape, NONE, 1);
        sc.frame(|ui| out = split(ui, &mut open, SplitOpts::default()));
        assert!(!open, "Escape closes it");
        assert_eq!(sc.ui.focused(), out.chevron, "the chevron has the keyboard again");
        sc.key(Key::Down, NONE, 1);
        sc.frame(|ui| out = split(ui, &mut open, SplitOpts::default()));
        assert!(open, "Down opens it");
    });
}

#[test]
fn a_split_action_whose_word_is_disabled_still_opens_its_list() {
    both(|t| {
        let mut sc = Scene::new(t);
        let (mut open, mut out) = (false, SplitOut::default());
        let off = SplitOpts { word_disabled: true, ..SplitOpts::default() };
        sc.frame(|ui| out = split(ui, &mut open, off));
        let (word, chevron) = (sc.rect(out.word.unwrap()), sc.rect(out.chevron.unwrap()));
        let list = sc.frame(|ui| out = split(ui, &mut open, off));
        sc.pic(&list).is(word.x + 4.0, word.y + word.h - 1.5, t.ground, "the word is outlined, not filled");
        sc.pic(&list).is(chevron.x + 1.5, chevron.y + chevron.h - 1.5, t.ground, "so is the chevron: one look for both parts");
        sc.pic(&list).is(word.x + 0.5, word.y + word.h / 2.0, t.edge, "the word's frame is the edge colour");
        sc.pic(&list).is(chevron.x + chevron.w - 0.5, chevron.y + chevron.h / 2.0, t.edge, "the chevron's, the same");
        sc.click(centre(word), 1);
        sc.frame(|ui| out = split(ui, &mut open, off));
        assert!(!out.clicked, "a disabled word does not act");
        sc.click(centre(chevron), 1);
        sc.frame(|ui| out = split(ui, &mut open, off));
        assert!(open, "the chevron opens the list");
        // Both disabled: nothing opens, and an open list closes.
        let both_off = SplitOpts { word_disabled: true, chevron_disabled: true, ..SplitOpts::default() };
        sc.frame(|ui| out = split(ui, &mut open, both_off));
        assert!(!open && out.list.is_none());
    });
}

/// A split action at (140, 200), 200 wide, opening `up` or under; the list as wide as `over` when given.
fn split_dir(ui: &mut Ui, open: &mut bool, up: bool, over: Option<Rect>) -> SplitOut {
    let mut out = SplitOut::default();
    ui.node("w", Style { w: Dim::Px(200.0), ..at(140.0, 200.0) }, |ui| {
        let opts = SplitOpts { up, list_over: over, ..SplitOpts::default() };
        let r = ui.split_action("g", "Generate", ActionLook::Primary, open, opts, |ui| {
            ui.group("details", |ui| {
                ui.action_row("a", "A choice with a long name that wants more room than the button");
            });
        });
        out.word = r.word.map(|w| w.id);
        out.chevron = Some(r.line.id);
        out.list = r.list;
    });
    out
}

#[test]
fn a_split_action_points_its_chevron_the_way_its_list_opens() {
    both(|t| {
        // The chevron's top row is two 2 px bars at its ends when it points down, a 2 px bar in its middle up.
        for (up, left_painted) in [(false, true), (true, false)] {
            let mut sc = Scene::new(t);
            let (mut open, mut out) = (false, SplitOut::default());
            sc.frame(|ui| out = split_dir(ui, &mut open, up, None));
            let list = sc.frame(|ui| out = split_dir(ui, &mut open, up, None));
            let c = sc.rect(out.chevron.unwrap());
            let (x, y) = (c.x + ((c.w - 8.0) / 2.0).floor(), (c.y + (c.h - 5.0) / 2.0).floor());
            let pic = sc.pic(&list);
            let (ink, bg) = (t.on_fill, t.fill);
            pic.is(x + 0.5, y + 0.5, if left_painted { ink } else { bg }, "the top row's left end");
            pic.is(x + 3.5, y + 0.5, if left_painted { bg } else { ink }, "the top row's middle");
            pic.is(x + 3.5, y + 4.5, if left_painted { ink } else { bg }, "the bottom row's middle");
        }
    });
}

#[test]
fn a_split_action_list_takes_the_rect_it_is_given_instead_of_the_button() {
    both(|t| {
        let mut sc = Scene::new(t);
        let (mut open, mut out) = (true, SplitOut::default());
        let row = Rect::new(30.0, 0.0, 340.0, 10.0);
        sc.frame(|ui| out = split_dir(ui, &mut open, true, Some(row)));
        sc.frame(|ui| out = split_dir(ui, &mut open, true, Some(row)));
        let list = sc.rect(out.list.expect("open"));
        assert!((list.x - 30.0).abs() < 0.01 && (list.w - 340.0).abs() < 0.01, "left edge and width of the rect: {list:?}");
        let button = sc.rect(out.word.unwrap());
        assert!(list.y + list.h <= button.y + 0.01, "still above the button");
        // Without it, the list is the button's width.
        sc.frame(|ui| out = split_dir(ui, &mut open, true, None));
        sc.frame(|ui| out = split_dir(ui, &mut open, true, None));
        let list = sc.rect(out.list.unwrap());
        assert!((list.x - 140.0).abs() < 0.01 && (list.w - 200.0).abs() < 0.01, "the button's: {list:?}");
    });
}

// ---- point list editor ----

const PCT: NumberSpec = NumberSpec { min: 0.0, max: 100.0, step: 1.0 };

/// A fan's curve in a 200 x 100 editor at (20, 20), and what the editor remembers.
struct Points {
    points: Vec<[f64; 2]>,
    edit: PointListEdit,
}

impl Points {
    fn new() -> Points {
        Points { points: vec![[0.0, 20.0], [40.0, 40.0], [60.0, 60.0], [100.0, 90.0]], edit: PointListEdit::default() }
    }

    fn frame(&mut self, sc: &mut Scene) -> (DrawList, Id) {
        let mut id = None;
        let list = sc.frame(|ui| {
            ui.node("at", at(20.0, 20.0), |ui| id = Some(point_list_edit(ui, "fan", &mut self.points, PCT, PCT, Vec2::new(200.0, 100.0), &mut self.edit).id));
        });
        (list, id.unwrap())
    }
}

/// The points' squares in the frame, in order: the fills taller than a segment's one pixel. Answers each one's rect.
fn squares(list: &DrawList) -> Vec<Rect> {
    list.cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Fill { rect, .. } if rect.h > 1.0 && rect.w == rect.h => Some(*rect),
            _ => None,
        })
        .collect()
}

/// A scene with the editor laid out, and where each point's square is.
fn points_scene(theme: Theme) -> (Scene, Points, Vec<Rect>) {
    let mut sc = Scene::new(theme);
    let mut p = Points::new();
    p.frame(&mut sc);
    let (list, _) = p.frame(&mut sc);
    let sq = squares(&list);
    (sc, p, sq)
}

#[test]
fn a_dragged_point_follows_the_pointer_but_never_passes_its_neighbours_and_an_end_moves_only_up_and_down() {
    let (mut sc, mut p, sq) = points_scene(Theme::dark());
    let press = |sc: &mut Scene, at: Vec2| {
        sc.pointer(at);
        sc.ui.event(&Event::PointerDown { pos: at, button: Button::Left, clicks: 1 });
    };
    // The second point, dragged up and far to the right past the third.
    press(&mut sc, centre(sq[1]));
    p.frame(&mut sc);
    sc.pointer(Vec2::new(centre(sq[3]).x, centre(sq[3]).y));
    p.frame(&mut sc);
    assert_eq!(p.points[1][0], p.points[2][0] - PCT.step, "held a step short of its neighbour");
    assert_eq!(p.points[1][1], 90.0);
    assert_eq!(p.edit.selected, 1);
    sc.ui.event(&Event::PointerUp { pos: centre(sq[3]), button: Button::Left });
    p.frame(&mut sc);
    assert_eq!(p.edit.drag, None);
    // The first point dragged right keeps its x.
    press(&mut sc, centre(sq[0]));
    p.frame(&mut sc);
    sc.pointer(Vec2::new(centre(sq[0]).x + 30.0, centre(sq[0]).y - 40.0));
    p.frame(&mut sc);
    assert_eq!(p.points[0][0], 0.0);
    assert!(p.points[0][1] > 20.0);
}

#[test]
fn a_double_click_adds_a_point_on_the_background_and_removes_one_on_a_point_and_a_right_click_removes_too() {
    let (mut sc, mut p, sq) = points_scene(Theme::dark());
    // Halfway between the second and third points in x, well below the segment.
    let gap = Vec2::new((centre(sq[1]).x + centre(sq[2]).x) / 2.0, centre(sq[0]).y + 5.0);
    sc.click(gap, 1);
    sc.ui.event(&Event::PointerDown { pos: gap, button: Button::Left, clicks: 2 });
    sc.ui.event(&Event::PointerUp { pos: gap, button: Button::Left });
    p.frame(&mut sc);
    assert_eq!(p.points.len(), 5);
    assert_eq!(p.points[2][0], 50.0, "put in its place by x");
    assert_eq!(p.edit.selected, 2);
    assert!(p.points.windows(2).all(|w| w[0][0] < w[1][0]));
    // The added point removed by a double click on it.
    let (list, _) = p.frame(&mut sc);
    let added = centre(squares(&list)[2]);
    sc.click(added, 1);
    p.frame(&mut sc);
    sc.click(added, 2);
    p.frame(&mut sc);
    assert_eq!(p.points.len(), 4);
    // A right click removes an inner point, and leaves an end.
    for at in [centre(sq[2]), centre(sq[3])] {
        sc.pointer(at);
        sc.ui.event(&Event::PointerDown { pos: at, button: Button::Right, clicks: 1 });
        sc.ui.event(&Event::PointerUp { pos: at, button: Button::Right });
        p.frame(&mut sc);
    }
    assert_eq!(p.points, vec![[0.0, 20.0], [40.0, 40.0], [100.0, 90.0]]);
}

#[test]
fn the_keys_pick_a_point_move_it_by_a_step_or_ten_add_one_halfway_and_remove_it() {
    let (mut sc, mut p, sq) = points_scene(Theme::dark());
    // A press on the first point focuses the editor and selects it.
    sc.click(centre(sq[0]), 1);
    p.frame(&mut sc);
    sc.key(Key::Right, CTRL, 1);
    sc.key(Key::Up, NONE, 1);
    sc.key(Key::Right, SHIFT, 1);
    p.frame(&mut sc);
    assert_eq!(p.edit.selected, 1);
    assert_eq!(p.points[1], [50.0, 41.0]);
    // Shift+Right once more would pass the third point: held a step short of it.
    sc.key(Key::Right, SHIFT, 1);
    p.frame(&mut sc);
    assert_eq!(p.points[1][0], 59.0);
    // Enter adds halfway along the segment after the selected point, and selects it; Delete removes it.
    sc.key(Key::Home, NONE, 1);
    sc.key(Key::Enter, NONE, 1);
    p.frame(&mut sc);
    assert_eq!(p.points[1], [30.0, 31.0]);
    assert_eq!(p.edit.selected, 1);
    sc.key(Key::Delete, NONE, 1);
    p.frame(&mut sc);
    assert_eq!(p.points.len(), 4);
    assert_eq!(p.edit.selected, 0);
    // An end is not removed, and its x does not move.
    sc.key(Key::End, NONE, 1);
    sc.key(Key::Delete, NONE, 1);
    sc.key(Key::Left, NONE, 1);
    p.frame(&mut sc);
    assert_eq!(p.points.len(), 4);
    assert_eq!(p.points[3], [100.0, 90.0]);
}

#[test]
fn a_point_grows_under_the_pointer_and_the_segments_are_crisp() {
    both(|t| {
        let (mut sc, mut p, sq) = points_scene(t);
        let (list, _) = p.frame(&mut sc);
        let rest = squares(&list)[2];
        sc.pointer(centre(sq[2]));
        let (list, _) = p.frame(&mut sc);
        let lit = squares(&list)[2];
        assert!(lit.w > rest.w, "grown under the pointer: {rest:?} to {lit:?}");
        let pic = sc.pic(&list);
        pic.is(lit.x, lit.y, t.text, "the grown point's corner");
        // The segments are whole pixels of the text colour, no antialiased grey: every pixel of their cells, outside
        // the points' squares drawn over them, reads exactly the text colour.
        let cells: Vec<Rect> = list
            .cmds
            .iter()
            .filter_map(|c| match c {
                Cmd::Fill { rect, .. } if rect.h == 1.0 => Some(*rect),
                _ => None,
            })
            .collect();
        assert!(!cells.is_empty());
        let squares = squares(&list);
        for r in cells {
            assert_eq!((r.x.fract(), r.y.fract()), (0.0, 0.0), "on whole pixels: {r:?}");
            for i in 0..r.w as usize {
                let x = r.x + i as f32;
                if !squares.iter().any(|s| s.contains(Vec2::new(x + 0.5, r.y + 0.5))) {
                    pic.is(x, r.y, t.text, "a segment's pixel");
                }
            }
        }
    });
}

#[test]
fn a_press_beside_a_point_selects_it_without_moving_it_and_a_drag_moves_it_by_the_pointer_s_move() {
    let (mut sc, mut p, sq) = points_scene(Theme::dark());
    let before = p.points[1];
    // Within reach of the second point but 5 px right of and 4 px above its centre.
    let beside = Vec2::new(centre(sq[1]).x + 5.0, centre(sq[1]).y - 4.0);
    sc.pointer(beside);
    sc.ui.event(&Event::PointerDown { pos: beside, button: Button::Left, clicks: 1 });
    p.frame(&mut sc);
    assert_eq!(p.edit.selected, 1);
    assert_eq!(p.points[1], before, "a press alone moves nothing");
    // Moved 20 px left: the point goes 20 px worth of x down from where it was, not to the pointer.
    sc.pointer(Vec2::new(beside.x - 20.0, beside.y));
    p.frame(&mut sc);
    let (list, _) = p.frame(&mut sc);
    let now = centre(squares(&list)[1]);
    // Within one step of x (1.91 px here), the snapping's due.
    assert!((now.x - (centre(sq[1]).x - 20.0)).abs() <= 2.0, "followed the move, not the pointer's spot: {now:?}");
    assert!((p.points[1][1] - before[1]).abs() <= PCT.step, "the pointer did not move up or down");
    sc.ui.event(&Event::PointerUp { pos: beside, button: Button::Left });
    p.frame(&mut sc);
}

#[test]
fn a_triple_press_on_the_background_keeps_the_point_its_double_press_added() {
    let (mut sc, mut p, sq) = points_scene(Theme::dark());
    let gap = Vec2::new((centre(sq[1]).x + centre(sq[2]).x) / 2.0, centre(sq[0]).y + 5.0);
    for clicks in 1..=3 {
        sc.click(gap, clicks);
        p.frame(&mut sc);
    }
    assert_eq!(p.points.len(), 5);
}

#[test]
fn enter_during_a_drag_keeps_the_held_point_held() {
    let (mut sc, mut p, sq) = points_scene(Theme::dark());
    // Selected the first point by keys, then hold the third with the pointer.
    sc.click(centre(sq[0]), 1);
    p.frame(&mut sc);
    let held = p.points[2];
    sc.pointer(centre(sq[2]));
    sc.ui.event(&Event::PointerDown { pos: centre(sq[2]), button: Button::Left, clicks: 1 });
    p.frame(&mut sc);
    // Enter adds a point after the first one, before the held one.
    sc.key(Key::Home, NONE, 1);
    sc.key(Key::Enter, NONE, 1);
    p.frame(&mut sc);
    assert_eq!(p.points.len(), 5);
    assert_eq!(p.edit.drag.map(|d| p.points[d]), Some(held), "the drag follows its point to its new place");
}

#[test]
fn a_right_press_is_reported_only_over_its_widget() {
    let mut sc = Scene::new(Theme::dark());
    let build = |ui: &mut Ui| ui.canvas("c", Style { w: Dim::Px(50.0), h: Dim::Px(50.0), ..at(20.0, 20.0) }, |_, _| Vec::new()).id;
    let mut id = None;
    sc.frame(|ui| id = Some(build(ui)));
    let id = id.unwrap();
    for (pos, want) in [(Vec2::new(30.0, 30.0), true), (Vec2::new(150.0, 30.0), false)] {
        sc.ui.event(&Event::PointerDown { pos, button: Button::Right, clicks: 1 });
        let mut got = None;
        sc.frame(|ui| {
            build(ui);
            got = Some(ui.right_pressed(id));
        });
        assert_eq!(got.unwrap().is_some(), want, "{pos:?}");
        assert!(sc.ui.focused().is_none(), "a right press focuses nothing");
    }
}

// ---- the series graph ----

const SERIES_LEN: usize = 21;
const SERIES_W: f32 = 200.0;
const DASH: &str = "\u{2014}";

/// Three series of 21 values: a ramp up, a ramp down with a gap, a load on a fixed axis that leaves it.
fn series_values() -> [Vec<Option<f64>>; 3] {
    [
        (0..SERIES_LEN).map(|i| Some(i as f64)).collect(),
        (0..SERIES_LEN).map(|i| if (8..11).contains(&i) { None } else { Some(100.0 - 3.0 * i as f64) }).collect(),
        (0..SERIES_LEN).map(|i| Some(if i % 5 == 0 { 140.0 } else { 20.0 + i as f64 })).collect(),
    ]
}

fn series_build(ui: &mut Ui, values: &[Vec<Option<f64>>; 3]) -> mere_ui::SeriesResp {
    let series = [
        Series { name: "Ramp", unit: "RPM", decimals: 0, values: &values[0], range: None },
        Series { name: "Down", unit: "", decimals: 1, values: &values[1], range: None },
        Series { name: "Load", unit: "%", decimals: 0, values: &values[2], range: Some((0.0, 100.0)) },
    ];
    let mut resp = None;
    ui.node("at", at(20.0, 20.0), |ui| resp = Some(series_graph(ui, "graph", &series, SERIES_W)));
    resp.unwrap()
}

fn texts(list: &DrawList) -> Vec<String> {
    list.cmds.iter().filter_map(|c| if let Cmd::Text { text, .. } = c { Some(text.clone()) } else { None }).collect()
}

#[test]
fn the_pointer_picks_an_instant_and_every_row_reads_its_value() {
    let values = series_values();
    let mut sc = Scene::new(Theme::dark());
    let mut resp = None;
    let rest = sc.frame(|ui| resp = Some(series_build(ui, &values)));
    let r = sc.rect(resp.unwrap().id);
    assert_eq!(resp.unwrap().pointed, None);
    let rest = texts(&rest);
    assert!(rest.contains(&"20 RPM".to_string()) && rest.contains(&"40.0".to_string()) && rest.contains(&"140 %".to_string()), "{rest:?}");

    for (share, want) in [(0.25f32, 5usize), (0.52, 10), (0.0, 0), (0.97, 19)] {
        sc.pointer(Vec2::new(r.x + share * r.w, r.y + 10.0));
        let list = sc.frame(|ui| resp = Some(series_build(ui, &values)));
        assert_eq!(resp.unwrap().pointed, Some(want), "share {share}");
        let t = texts(&list);
        let down = values[1][want].map_or(DASH.to_string(), |v| format!("{v:.1}"));
        for expect in [format!("{want} RPM"), down, format!("{} %", values[2][want].unwrap())] {
            assert!(t.contains(&expect), "share {share}: {expect} in {t:?}");
        }
    }
    // The last pixel column is the share just under 1: the last instant.
    sc.pointer(Vec2::new(r.x + r.w - 0.5, r.y + 10.0));
    sc.frame(|ui| resp = Some(series_build(ui, &values)));
    assert_eq!(resp.unwrap().pointed, Some(20));
    // Over the gap the value is missing: an em dash.
    sc.pointer(Vec2::new(r.x + 0.45 * r.w, r.y + 10.0));
    let list = sc.frame(|ui| resp = Some(series_build(ui, &values)));
    assert_eq!(resp.unwrap().pointed, Some(9));
    assert!(texts(&list).contains(&DASH.to_string()));
    // Away again: the last values.
    sc.pointer(Vec2::new(350.0, 250.0));
    let list = sc.frame(|ui| resp = Some(series_build(ui, &values)));
    assert_eq!(resp.unwrap().pointed, None);
    assert!(texts(&list).contains(&"20 RPM".to_string()));
}

#[test]
fn a_plot_has_only_the_ground_the_text_and_the_muted_colour() {
    both(|theme| {
        let values = series_values();
        for pointed in [false, true] {
            let mut sc = Scene::new(theme);
            let mut resp = None;
            sc.frame(|ui| resp = Some(series_build(ui, &values)));
            let r = sc.rect(resp.unwrap().id);
            if pointed {
                sc.pointer(Vec2::new(r.x + 0.5 * r.w, r.y + 10.0));
            }
            let list = sc.frame(|ui| resp = Some(series_build(ui, &values)));
            let r = sc.rect(resp.unwrap().id);
            let pic = sc.pic(&list);
            assert_eq!((r.x.fract(), r.y.fract()), (0.0, 0.0), "the graph stands on a whole pixel");
            let row = (r.h - 2.0 * mere_ui::tokens::GAP) / 3.0;
            let (mut lit, mut dim) = (0, 0);
            for n in 0..3 {
                let top = r.y + n as f32 * (row + mere_ui::tokens::GAP) + row - mere_ui::PLOT_H;
                assert_eq!(top.fract(), 0.0, "the plot stands on a whole pixel");
                for y in 0..mere_ui::PLOT_H as i32 {
                    for x in 0..SERIES_W as i32 {
                        let (px, py) = (r.x + x as f32, top + y as f32);
                        let got = pic.at(px, py);
                        let near = |c: Color| [c.r, c.g, c.b].map(|v| (v * 255.0).round() as i32).iter().zip(got).all(|(a, b)| (*a - b as i32).abs() <= 1);
                        assert!(near(theme.ground) || near(theme.text) || near(theme.muted), "grey at ({px}, {py}): {got:?}");
                        lit += near(theme.text) as usize;
                        dim += (near(theme.muted) && !near(theme.text)) as usize;
                    }
                }
            }
            assert!(lit > 100, "the lines are drawn");
            assert_eq!(dim > 0, pointed, "the now line shows only under the pointer");
        }
    });
}
