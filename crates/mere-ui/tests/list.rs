
#[allow(unused_imports)]
use mere_ui::tokens::*;
use mere_app::{Button, Event};
use mere_draw::{Cmd, DrawList};
use mere_math::{Color, Rect, Vec2};
use mere_layout::{Dim, Display, Edges, Insets, Position, Style};
use mere_ui::{ARROW, GUTTER, ListRow, PLOT_H, Resp, RowOpts, ScrollOpts, ScrollResp, THUMB_W, TextLook, Theme, Tone, Ui, ellipsize, ellipsize_start, scroll_style};

const ROW_H: f32 = 18.0 + 2.0 * INSET_TIGHT;
const CONTENT_H: f32 = 20.0 * ROW_H + SECTION;
const MAX: f32 = CONTENT_H - 200.0;
const BOX_W: f32 = 330.0 + GUTTER;
const TRACK_H: f32 = 200.0 - 2.0 * ARROW;
const THUMB_H: f32 = TRACK_H * 200.0 / CONTENT_H;
const BOX_Y: f32 = 20.0 + 16.5 + 6.0;

const SIZE: Vec2 = Vec2::new(860.0, 600.0);

fn body() -> TextLook {
    TextLook::body(Tone::Text)
}

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 0.01, "{a} != {b}");
}

fn same(a: Color, b: Color) {
    let px = |c: Color| [c.r, c.g, c.b].map(|v| (v * 255.0).round() as i32);
    assert_eq!(px(a), px(b), "{a:?} != {b:?}");
}

fn same_px(a: Color, b: Color) -> bool {
    let px = |c: Color| [c.r, c.g, c.b].map(|v| (v * 255.0).round() as i32);
    px(a) == px(b)
}

fn texts(l: &DrawList) -> Vec<(Vec2, String, Color)> {
    l.cmds.iter().filter_map(|c| if let Cmd::Text { at, text, color, .. } = c { Some((*at, text.clone(), *color)) } else { None }).collect()
}

fn text_at(l: &DrawList, s: &str) -> (Vec2, Color) {
    let (at, _, c) = texts(l).into_iter().find(|t| t.1 == s).unwrap_or_else(|| panic!("no text {s:?} in {:?}", texts(l)));
    (at, c)
}

fn fills(l: &DrawList) -> Vec<(Rect, Color)> {
    l.cmds.iter().filter_map(|c| if let Cmd::Fill { rect, color } = c { Some((*rect, *color)) } else { None }).collect()
}

fn abs_at(x: f32, y: f32, w: f32) -> Style {
    Style {
        position: Position::Absolute,
        inset: Insets { left: Dim::Px(x), top: Dim::Px(y), ..Insets::default() },
        column: true,
        w: Dim::Px(w),
        gap: Vec2::new(0.0, 6.0),
        ..Style::default()
    }
}

fn mv(ui: &mut Ui, x: f32, y: f32) {
    ui.event(&Event::PointerMoved { pos: Vec2::new(x, y) });
}
fn wheel(ui: &mut Ui, x: f32, y: f32, delta: f32) {
    ui.event(&Event::Wheel { pos: Vec2::new(x, y), delta });
}

fn fixture(ui: &mut Ui, y: &mut f32, opts: impl Fn(usize) -> RowOpts) -> (DrawList, ScrollResp, Vec<Resp>) {
    ui.begin_frame(SIZE);
    let mut sr = None;
    let mut rows = Vec::new();
    ui.node("block", abs_at(20.0, 20.0, 330.0), |ui| {
        ui.list_head("head", "biome", "typical width", "share");
        let style = Style { h: Dim::Px(200.0), grow: 0.0, basis: Dim::Auto, ..scroll_style() };
        sr = Some(ui.scroll("list", y, style, ScrollOpts::LIST, |ui| {
            for i in 0..20 {
                let (name, width, share) =
                    if i == 0 { ("Windswept gravelly hills".to_string(), "1,250 blocks", "12.3%") } else { (format!("Biome {i}"), "350 blocks", "1.0%") };
                let row = ListRow { swatch: Color::hex(0x6a9a4a), name: &name, width, share };
                rows.push(ui.list_row(&format!("row{i}"), &row, opts(i)));
            }
        }));
    });
    let list = ui.end_frame().clone();
    (list, sr.unwrap(), rows)
}

fn plain(_: usize) -> RowOpts {
    RowOpts::default()
}

#[test]
fn ellipsize_cases() {
    let s = "Windswept gravelly hills";
    assert_eq!(ellipsize(s, body(), 172.8), s);
    assert_eq!(ellipsize(s, body(), 172.7), format!("{}\u{2026}", &s[..22]));
    assert_eq!(ellipsize(s, body(), 153.4), "Windswept gravelly h\u{2026}");
    assert_eq!(ellipsize(s, body(), 5.0), "\u{2026}");
    assert_eq!(ellipsize("", body(), 5.0), "");
}

#[test]
fn ellipsize_start_keeps_the_end() {
    let s = r"C:\Users\someone\AppData\Roaming\.minecraft-exploration";
    assert_eq!(ellipsize_start(s, body(), 1000.0), s);
    let cut = ellipsize_start(s, body(), 20.0 * 7.2);
    assert_eq!(cut, format!("\u{2026}{}", &s[s.len() - 19..]));
    assert_eq!(ellipsize_start(s, body(), 5.0), "\u{2026}");
    assert_eq!(ellipsize_start("", body(), 5.0), "");
}

#[test]
fn first_frame_has_no_gutter_and_asks_again() {
    let mut ui = Ui::new(Theme::dark());
    let mut y = 0.0;
    let (list, sr, _) = fixture(&mut ui, &mut y, plain);
    let (at, _) = text_at(&list, "Windswept gravelly hi\u{2026}");
    near(at.x, 20.0 + 12.0 + 8.0);
    assert!(ui.want_redraw(), "the list overflows, so the gutter comes one frame later");
    assert_eq!(sr.max, 0.0);
}

#[test]
fn second_frame_reserves_the_gutter() {
    let mut ui = Ui::new(Theme::dark());
    let mut y = 0.0;
    fixture(&mut ui, &mut y, plain);
    let (list, sr, _) = fixture(&mut ui, &mut y, plain);
    assert!(!ui.want_redraw());
    text_at(&list, "Windswept gravelly h\u{2026}");
    near(text_at(&list, "1,250 blocks").0.x, 200.4);
    near(text_at(&list, "12.3%").0.x, 302.0);
    near(302.0 + 36.0, 338.0);
    near(sr.max, 344.0);
    assert!(sr.overflow);
}

#[test]
fn thumb_at_thirty_percent() {
    let mut ui = Ui::new(Theme::dark());
    let mut y = 0.0;
    fixture(&mut ui, &mut y, plain);
    let (l2, _, _) = fixture(&mut ui, &mut y, plain);
    let row0 = text_at(&l2, "Windswept gravelly h\u{2026}").0.y;
    y = 0.3 * MAX;
    let (l3, _, _) = fixture(&mut ui, &mut y, plain);
    let t = Theme::dark();
    let thumb = fills(&l3).into_iter().find(|(r, c)| r.w == THUMB_W && same_px(*c, t.muted)).expect("a thumb").0;
    near(thumb.x, 355.0);
    near(thumb.y, BOX_Y + ARROW + (TRACK_H - THUMB_H) * 0.3);
    near(thumb.h, THUMB_H);
    let track = fills(&l3).into_iter().find(|(r, c)| r.w == 1.0 && r.h > 100.0 && same_px(*c, t.line)).expect("a track").0;
    near(track.x, 356.0);
    near(track.y, BOX_Y + ARROW);
    near(track.h, TRACK_H);
    near(text_at(&l3, "Windswept gravelly h\u{2026}").0.y, row0 - 0.3 * MAX);
}

fn chevrons(l: &DrawList) -> Vec<(bool, Color)> {
    l.cmds
        .iter()
        .filter_map(|c| match c {
            Cmd::Polyline { points, width, color } if points.len() == 3 && *width == 1.0 => Some((points[1].y < 142.5, *color)),
            _ => None,
        })
        .collect()
}

#[test]
fn arrows_show_only_where_content_is_left() {
    let mut ui = Ui::new(Theme::dark());
    let mut y = 0.0;
    fixture(&mut ui, &mut y, plain);
    fixture(&mut ui, &mut y, plain);
    let (l, _, _) = fixture(&mut ui, &mut y, plain);
    assert_eq!(chevrons(&l).iter().map(|c| c.0).collect::<Vec<_>>(), [false]);
    y = 150.0;
    let (l, _, _) = fixture(&mut ui, &mut y, plain);
    let mut both: Vec<_> = chevrons(&l).iter().map(|c| c.0).collect();
    both.sort();
    assert_eq!(both, [false, true]);
    y = MAX;
    let (l, _, _) = fixture(&mut ui, &mut y, plain);
    assert_eq!(chevrons(&l).iter().map(|c| c.0).collect::<Vec<_>>(), [true]);
    assert!(same_px(chevrons(&l)[0].1, Theme::dark().muted));
}

#[test]
fn an_arrow_click_scrolls_one_wheel_step() {
    let mut ui = Ui::new(Theme::dark());
    let mut y = 0.0;
    fixture(&mut ui, &mut y, plain);
    fixture(&mut ui, &mut y, plain);
    let click = |ui: &mut Ui, y: &mut f32, p: Vec2| {
        ui.event(&Event::PointerDown { pos: p, button: Button::Left, clicks: 1 });
        fixture(ui, y, plain);
        ui.event(&Event::PointerUp { pos: p, button: Button::Left });
        fixture(ui, y, plain);
    };
    let (top, bottom) = (Vec2::new(354.5, 47.5), Vec2::new(354.5, 237.5));
    click(&mut ui, &mut y, top);
    near(y, 0.0);
    click(&mut ui, &mut y, bottom);
    near(y, 100.0);
    click(&mut ui, &mut y, top);
    near(y, 0.0);
}

#[test]
fn the_thumb_takes_the_text_colour_while_hovered() {
    let mut ui = Ui::new(Theme::dark());
    let mut y = 0.0;
    fixture(&mut ui, &mut y, plain);
    fixture(&mut ui, &mut y, plain);
    let t = Theme::dark();
    mv(&mut ui, 356.0, 60.0);
    let (l, _, _) = fixture(&mut ui, &mut y, plain);
    assert!(fills(&l).iter().any(|(r, c)| r.w == THUMB_W && same_px(*c, t.text)));
    mv(&mut ui, 100.0, 60.0);
    let (l, _, _) = fixture(&mut ui, &mut y, plain);
    assert!(fills(&l).iter().any(|(r, c)| r.w == THUMB_W && same_px(*c, t.muted)));
}

#[test]
fn fade_bands() {
    let mut ui = Ui::new(Theme::dark());
    let mut y = 0.0;
    fixture(&mut ui, &mut y, plain);
    let (l, _, _) = fixture(&mut ui, &mut y, plain);
    let g = Theme::dark().ground;
    let bands: Vec<_> = fills(&l).into_iter().filter(|(r, c)| r.h == 1.0 && r.w == BOX_W && c.r == g.r && c.a < 1.0).collect();
    assert_eq!(bands.len(), 28);
    near(bands[0].0.y, 42.5 + 172.0);
    near(bands[0].1.a, 0.5 / 28.0);
    near(bands[27].0.y, 42.5 + 199.0);
    near(bands[27].1.a, 27.5 / 28.0);
    assert!(bands.iter().all(|(r, _)| r.x == 20.0));
}

#[test]
fn wheel_scrolls_clamps_and_needs_the_pointer_inside() {
    let mut ui = Ui::new(Theme::dark());
    let mut y = 0.0;
    fixture(&mut ui, &mut y, plain);
    fixture(&mut ui, &mut y, plain);
    wheel(&mut ui, 100.0, 100.0, -1.0);
    fixture(&mut ui, &mut y, plain);
    near(y, 100.0);
    wheel(&mut ui, 100.0, 100.0, -10.0);
    fixture(&mut ui, &mut y, plain);
    near(y, MAX);
    wheel(&mut ui, 500.0, 100.0, 5.0);
    fixture(&mut ui, &mut y, plain);
    near(y, MAX);
    wheel(&mut ui, 100.0, 100.0, 10.0);
    fixture(&mut ui, &mut y, plain);
    near(y, 0.0);
}

#[test]
fn hidden_rows_take_no_pointer() {
    let mut ui = Ui::new(Theme::dark());
    let mut y = 0.0;
    fixture(&mut ui, &mut y, plain);
    fixture(&mut ui, &mut y, plain);
    y = 92.4;
    fixture(&mut ui, &mut y, plain);
    mv(&mut ui, 100.0, 30.0);
    let (_, _, rows) = fixture(&mut ui, &mut y, plain);
    assert!(!rows[3].hovered);
    mv(&mut ui, 100.0, 60.0);
    let (l, _, rows) = fixture(&mut ui, &mut y, plain);
    assert!(rows[4].hovered);
    let name = text_at(&l, "Biome 4");
    let w = body().width("Biome 4");
    assert!(fills(&l).iter().any(|(r, _)| r.h == 1.0 && (r.x - name.0.x).abs() < 0.01 && (r.w - w).abs() < 0.01), "an underline under the name");
}

#[test]
fn thumb_drag() {
    let mut ui = Ui::new(Theme::dark());
    let mut y = 0.0;
    fixture(&mut ui, &mut y, plain);
    fixture(&mut ui, &mut y, plain);
    y = 92.4;
    fixture(&mut ui, &mut y, plain);
    let room = TRACK_H - THUMB_H;
    let c = Vec2::new(356.0, BOX_Y + ARROW + room * 92.4 / MAX + THUMB_H / 2.0);
    ui.event(&Event::PointerDown { pos: c, button: Button::Left, clicks: 1 });
    fixture(&mut ui, &mut y, plain);
    near(y, 92.4);
    mv(&mut ui, c.x, c.y + 50.0);
    fixture(&mut ui, &mut y, plain);
    near(y, 92.4 + 50.0 / room * MAX);
    ui.event(&Event::PointerUp { pos: Vec2::new(c.x, c.y + 50.0), button: Button::Left });
    fixture(&mut ui, &mut y, plain);
    let held = y;
    mv(&mut ui, c.x, c.y + 80.0);
    fixture(&mut ui, &mut y, plain);
    near(y, held);
}

#[test]
fn opacity_states() {
    let t = Theme::dark();
    let swatch = Color::hex(0x6a9a4a);
    let scene = |ui: &mut Ui, opts: RowOpts, pointer: Option<Vec2>| {
        if let Some(p) = pointer {
            ui.event(&Event::PointerMoved { pos: p });
        }
        ui.begin_frame(SIZE);
        let mut r = None;
        ui.node("block", abs_at(20.0, 20.0, 330.0), |ui| {
            r = Some(ui.list_row("row", &ListRow { swatch, name: "Plains", width: "350 blocks", share: "1.0%" }, opts));
        });
        let l = ui.end_frame().clone();
        (l, r.unwrap())
    };
    let choosing = RowOpts { choosing: true, ..RowOpts::default() };
    let mut ui = Ui::new(t);
    let (l, _) = scene(&mut ui, choosing, None);
    same(text_at(&l, "Plains").1, t.faded(t.text, FADE_DIM));
    scene(&mut ui, choosing, Some(Vec2::new(100.0, 32.0)));
    let (l, r) = scene(&mut ui, choosing, None);
    assert!(r.hovered);
    same(text_at(&l, "Plains").1, t.faded(t.text, FADE_LIT));
    let (l, _) = scene(&mut ui, RowOpts { pressed: true, ..choosing }, None);
    same(text_at(&l, "Plains").1, t.text);

    let mut ui = Ui::new(t);
    let absent = RowOpts { absent: true, ..RowOpts::default() };
    let (l, _) = scene(&mut ui, absent, None);
    same(text_at(&l, "Plains").1, t.muted);
    assert!(fills(&l).iter().any(|(r, c)| r.w == 12.0 && r.h == 12.0 && c.r == t.faded(swatch, FADE_DIM).r && c.g == t.faded(swatch, FADE_DIM).g));
    assert!(texts(&l).iter().all(|t| t.1 != "350 blocks" && t.1 != "1.0%"), "an absent row has no width or share");
    ui.event(&Event::PointerMoved { pos: Vec2::new(100.0, 32.0) });
    scene(&mut ui, absent, None);
    ui.event(&Event::PointerDown { pos: Vec2::new(100.0, 32.0), button: Button::Left, clicks: 1 });
    scene(&mut ui, absent, None);
    ui.event(&Event::PointerUp { pos: Vec2::new(100.0, 32.0), button: Button::Left });
    let (_, r) = scene(&mut ui, absent, None);
    assert!(!r.clicked);
}

#[test]
fn legend_columns() {
    let t = Theme::dark();
    let mut ui = Ui::new(t);
    ui.begin_frame(SIZE);
    ui.node("block", abs_at(20.0, 20.0, 330.0), |ui| {
        ui.list_head("head", "biome", "typical width", "share");
    });
    let l = ui.end_frame().clone();
    near(text_at(&l, "share").0.x, 350.0 - 33.0);
    near(text_at(&l, "typical width").0.x, 350.0 - 39.6 - 8.0 - 85.8);
    let (at, color) = text_at(&l, "biome");
    near(at.x, 20.0 + 12.0 + 8.0);
    same(color, t.muted);
    let mut ui = Ui::new(t);
    ui.begin_frame(SIZE);
    ui.node("block", abs_at(20.0, 20.0, 330.0), |ui| {
        ui.list_head("head", "biome", "w", "s");
    });
    let l = ui.end_frame().clone();
    near(text_at(&l, "w").0.x, 350.0 - 39.6 - 8.0 - 6.6);
    near(text_at(&l, "s").0.x, 350.0 - 6.6);
}

#[test]
fn trend_row_layout() {
    let mut ui = Ui::new(Theme::dark());
    ui.begin_frame(SIZE);
    let mut plots = Vec::new();
    let col = Style { display: Display::Flex, pad: Edges::default(), ..abs_at(20.0, 20.0, 140.0) };
    ui.node("history", Style { gap: Vec2::new(0.0, 8.0), ..col }, |ui| {
        plots.push(ui.trend_row("a", "Typical flat zone", "41.2%", Vec::new()));
        plots.push(ui.trend_row("b", "Sea", "5.0%", Vec::new()));
    });
    let l = ui.end_frame().clone();
    let (name, _) = text_at(&l, "Typical flat\u{2026}");
    near(name.x, 20.0);
    near(text_at(&l, "41.2%").0.x, 20.0 + 104.0);
    let p = ui.rect(plots[0]).unwrap();
    near(p.y, 20.0 + 18.0);
    near(p.h, PLOT_H);
    near(p.w, 140.0);
    near(ui.rect(plots[1]).unwrap().y, 20.0 + 58.0 + 18.0);
}
