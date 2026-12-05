//! The search list: matching, the choice settled among the matches, moved by the keys while the field keeps the
//! keyboard, opened and left by Enter and Escape, chosen by a press, kept in view.

use mere_app::{Button, Event, Key, Mods};
use mere_draw::DrawList;
use mere_layout::{Dim, Style};
use mere_math::Vec2;
use mere_ui::{Id, LIST_ROW, SearchItem, SearchListOpts, SearchListResp, Theme, Ui, matching};

const SIZE: Vec2 = Vec2::new(400.0, 300.0);

const NAMES: [&str; 5] = ["Alpha", "Beta", "Gamma", "Delta", "Alphabet"];

fn items<'a>(names: &[&'a str]) -> Vec<SearchItem<'a>> {
    names.iter().map(|&label| SearchItem { label, detail: "" }).collect()
}

struct Model {
    search: String,
    chosen: Option<usize>,
    y: f32,
}

impl Model {
    fn new() -> Model {
        Model { search: String::new(), chosen: Some(0), y: 0.0 }
    }
}

fn frame(ui: &mut Ui, m: &mut Model, list: &[SearchItem], opts: SearchListOpts, height: f32) -> (SearchListResp, DrawList) {
    ui.begin_frame(SIZE);
    let mut resp = SearchListResp::default();
    let boxed = Style { column: true, w: Dim::Px(300.0), h: Dim::Px(height), ..Style::default() };
    ui.node("box", boxed, |ui| {
        resp = ui.search_list("list", list, &mut m.search, &mut m.chosen, &mut m.y, opts);
    });
    let l = ui.end_frame().clone();
    (resp, l)
}

fn field() -> SearchListOpts<'static> {
    SearchListOpts { field: true, no_match: "none", ..SearchListOpts::default() }
}

fn key(ui: &mut Ui, k: Key) {
    ui.event(&Event::Key { key: k, mods: Mods::default() });
}

fn row_id(i: usize) -> Id {
    Id::ROOT.child("box").child("list").child("rows").child(&format!("row{i}"))
}

#[test]
fn matching_keeps_order_and_ignores_case_and_spaces() {
    let list = items(&NAMES);
    assert_eq!(matching(&list, "alpha"), vec![0, 4]);
    assert_eq!(matching(&list, "  ALPHA "), vec![0, 4]);
    assert_eq!(matching(&list, "ta"), vec![1, 3]);
    assert_eq!(matching(&list, "zzz"), Vec::<usize>::new());
    assert_eq!(matching(&list, ""), vec![0, 1, 2, 3, 4]);
    assert_eq!(matching(&list, "   "), vec![0, 1, 2, 3, 4]);
}

#[test]
fn the_choice_settles_on_the_first_match_when_the_search_leaves_it_out() {
    let list = items(&NAMES);
    let mut ui = Ui::new(Theme::dark());
    let mut m = Model::new();
    m.search = "gamma".into();
    m.y = 40.0;
    let (r, _) = frame(&mut ui, &mut m, &list, field(), 200.0);
    assert_eq!(m.chosen, Some(2));
    assert!(r.chosen_changed);
    m.search = "zzz".into();
    let (r, _) = frame(&mut ui, &mut m, &list, field(), 200.0);
    assert_eq!(m.chosen, None);
    assert!(r.chosen_changed);
    m.search = String::new();
    let (r, _) = frame(&mut ui, &mut m, &list, field(), 200.0);
    assert_eq!(m.chosen, Some(0));
    assert!(r.chosen_changed);
    let (r, _) = frame(&mut ui, &mut m, &list, field(), 200.0);
    assert!(!r.chosen_changed);
}

#[test]
fn down_and_up_move_the_choice_among_the_matches_while_the_field_has_the_keyboard() {
    let list = items(&NAMES);
    let mut ui = Ui::new(Theme::dark());
    let mut m = Model::new();
    m.search = "alpha".into();
    let (r, _) = frame(&mut ui, &mut m, &list, SearchListOpts { focus: true, ..field() }, 200.0);
    assert!(r.focused);
    assert_eq!(m.chosen, Some(0));
    key(&mut ui, Key::Down);
    let (r, _) = frame(&mut ui, &mut m, &list, field(), 200.0);
    assert_eq!(m.chosen, Some(4));
    assert!(r.chosen_changed && r.focused);
    key(&mut ui, Key::Down);
    frame(&mut ui, &mut m, &list, field(), 200.0);
    assert_eq!(m.chosen, Some(4), "no wrap");
    key(&mut ui, Key::Up);
    let (r, _) = frame(&mut ui, &mut m, &list, field(), 200.0);
    assert_eq!(m.chosen, Some(0));
    assert!(r.chosen_changed && r.focused);
    assert_eq!(m.search, "alpha");
}

#[test]
fn enter_opens_and_escape_goes_back() {
    let list = items(&NAMES);
    let mut ui = Ui::new(Theme::dark());
    let mut m = Model::new();
    frame(&mut ui, &mut m, &list, SearchListOpts { focus: true, ..field() }, 200.0);
    key(&mut ui, Key::Enter);
    let (r, _) = frame(&mut ui, &mut m, &list, field(), 200.0);
    assert!(r.opened && !r.back);
    key(&mut ui, Key::Escape);
    let (r, _) = frame(&mut ui, &mut m, &list, field(), 200.0);
    assert!(r.back && !r.opened);
    let (r, _) = frame(&mut ui, &mut m, &list, field(), 200.0);
    assert!(!r.back && !r.opened);
}

#[test]
fn a_press_on_a_row_chooses_it() {
    let list = items(&NAMES);
    let mut ui = Ui::new(Theme::dark());
    let mut m = Model::new();
    frame(&mut ui, &mut m, &list, field(), 200.0);
    let r = ui.rect(row_id(2)).expect("laid out");
    let p = Vec2::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
    ui.event(&Event::PointerMoved { pos: p });
    frame(&mut ui, &mut m, &list, field(), 200.0);
    ui.event(&Event::PointerDown { pos: p, button: Button::Left, clicks: 1 });
    let (r, _) = frame(&mut ui, &mut m, &list, field(), 200.0);
    ui.event(&Event::PointerUp { pos: p, button: Button::Left });
    let (r2, _) = frame(&mut ui, &mut m, &list, field(), 200.0);
    assert_eq!(m.chosen, Some(2));
    assert!(r.chosen_changed || r2.chosen_changed);
}

#[test]
fn without_a_field_home_and_end_reach_the_ends() {
    let list = items(&NAMES);
    let mut ui = Ui::new(Theme::dark());
    let mut m = Model::new();
    let plain = SearchListOpts::default();
    let (r, _) = frame(&mut ui, &mut m, &list, SearchListOpts { focus: true, ..plain }, 200.0);
    assert!(r.focused);
    key(&mut ui, Key::End);
    let (r, _) = frame(&mut ui, &mut m, &list, plain, 200.0);
    assert_eq!(m.chosen, Some(4));
    assert!(r.chosen_changed && r.focused);
    key(&mut ui, Key::Home);
    frame(&mut ui, &mut m, &list, plain, 200.0);
    assert_eq!(m.chosen, Some(0));
    key(&mut ui, Key::Down);
    frame(&mut ui, &mut m, &list, plain, 200.0);
    assert_eq!(m.chosen, Some(1));
}

#[test]
fn the_list_scrolls_to_keep_the_chosen_row_in_view() {
    let names: Vec<String> = (0..30).map(|i| format!("Item {i:02}")).collect();
    let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
    let list = items(&refs);
    let mut ui = Ui::new(Theme::dark());
    let mut m = Model::new();
    let plain = SearchListOpts::default();
    frame(&mut ui, &mut m, &list, SearchListOpts { focus: true, ..plain }, 200.0);
    frame(&mut ui, &mut m, &list, plain, 200.0);
    let view = ui.rect(Id::ROOT.child("box").child("list").child("rows")).expect("laid out").h;
    key(&mut ui, Key::End);
    frame(&mut ui, &mut m, &list, plain, 200.0);
    assert_eq!(m.chosen, Some(29));
    assert!(m.y > 0.0);
    let bottom = 30.0 * LIST_ROW;
    assert!(bottom <= m.y + view + 1e-3, "{bottom} > {} + {view}", m.y);
    key(&mut ui, Key::Home);
    frame(&mut ui, &mut m, &list, plain, 200.0);
    assert_eq!(m.chosen, Some(0));
    assert_eq!(m.y, 0.0);
}

fn rows_view(ui: &Ui) -> mere_math::Rect {
    ui.rect(Id::ROOT.child("box").child("list").child("rows")).expect("laid out")
}

fn in_view(ui: &Ui, i: usize) -> bool {
    let (v, r) = (rows_view(ui), ui.rect(row_id(i)).expect("laid out"));
    r.y >= v.y - 1e-3 && r.y + r.h <= v.y + v.h + 1e-3
}

#[test]
fn the_list_opens_scrolled_to_the_chosen_row() {
    let names: Vec<String> = (0..30).map(|i| format!("Item {i:02}")).collect();
    let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
    let list = items(&refs);
    let mut ui = Ui::new(Theme::dark());
    let mut m = Model::new();
    m.chosen = Some(25);
    let plain = SearchListOpts::default();
    for _ in 0..3 {
        frame(&mut ui, &mut m, &list, plain, 200.0);
    }
    assert!(m.y > 0.0);
    assert!(in_view(&ui, 25), "the chosen row is in view at start");
}

#[test]
fn rows_with_a_detail_line_are_kept_in_view() {
    let names: Vec<String> = (0..30).map(|i| format!("Item {i:02}")).collect();
    let list: Vec<SearchItem> = names.iter().map(|s| SearchItem { label: s.as_str(), detail: "detail" }).collect();
    let mut ui = Ui::new(Theme::dark());
    let mut m = Model::new();
    let plain = SearchListOpts::default();
    frame(&mut ui, &mut m, &list, SearchListOpts { focus: true, ..plain }, 200.0);
    frame(&mut ui, &mut m, &list, plain, 200.0);
    assert!(ui.rect(row_id(0)).expect("laid out").h > LIST_ROW, "a detail row is taller");
    for _ in 0..12 {
        key(&mut ui, Key::Down);
        frame(&mut ui, &mut m, &list, plain, 200.0);
        frame(&mut ui, &mut m, &list, plain, 200.0);
        assert!(in_view(&ui, m.chosen.unwrap()), "row {:?} in view", m.chosen);
    }
    key(&mut ui, Key::End);
    frame(&mut ui, &mut m, &list, plain, 200.0);
    frame(&mut ui, &mut m, &list, plain, 200.0);
    assert!(in_view(&ui, 29));
    key(&mut ui, Key::Home);
    frame(&mut ui, &mut m, &list, plain, 200.0);
    assert_eq!(m.y, 0.0);
}
