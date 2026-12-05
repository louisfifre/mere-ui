//! The record browser: its state, the wide and the narrow template, the keys that move between panes, and two pictures.

use mere_app::{App, Event, Gfx, Key, Mods};
use mere_draw::{Cmd, DrawList};
use mere_layout::{Dim, Style};
use mere_math::Vec2;
use mere_ui::{BrowserState, BrowserWords, Group, Pane, Property, Record, Theme, Ui, WIDE_MIN};

fn record(name: &str) -> Record {
    Record { name: name.into(), line: Some(format!("{name} line")), ..Record::default() }
}

fn groups() -> Vec<Group> {
    let iron = Record {
        name: "Iron".into(),
        line: Some("A common metal".into()),
        properties: vec![
            Property { name: "Mass".into(), value: "7.5".into(), unit: Some("kg".into()), origin: "Game files".into(), checked: Some("Checked in 2026".into()) },
            Property { name: "Colour".into(), value: "Grey".into(), unit: None, origin: "Game files".into(), checked: None },
        ],
        checked: "Checked on the 5th".into(),
    };
    vec![
        Group { name: "Alpha".into(), detail: "3".into(), records: vec![iron, record("Gold"), record("Copper")] },
        Group { name: "Beta".into(), detail: "1".into(), records: vec![record("Zinc")] },
    ]
}

fn words() -> BrowserWords<'static> {
    BrowserWords {
        groups: "Groups",
        search: "Search",
        properties: "Properties",
        no_match: "Nothing matches",
        no_line: "No line",
        no_properties: "No properties",
        no_record: "No record",
        back: "Back",
    }
}

fn frame(ui: &mut Ui, gs: &[Group], s: &mut BrowserState, width: f32) -> (mere_ui::BrowserResp, DrawList) {
    ui.begin_frame(Vec2::new(width, 700.0));
    let mut resp = Default::default();
    let body = Style { column: true, w: Dim::Pct(100.0), h: Dim::Pct(100.0), ..Style::default() };
    ui.node("body", body, |ui| resp = ui.record_browser("browser", gs, s, words()));
    (resp, ui.end_frame().clone())
}

fn key(ui: &mut Ui, k: Key) {
    ui.event(&Event::Key { key: k, mods: Mods::default() });
}

fn texts(l: &DrawList) -> Vec<String> {
    l.cmds.iter().filter_map(|c| if let Cmd::Text { text, .. } = c { Some(text.clone()) } else { None }).collect()
}

fn has(l: &DrawList, s: &str) -> bool {
    texts(l).iter().any(|t| t == s)
}

#[test]
fn state_starts_on_the_first_group_and_record() {
    let gs = groups();
    let s = BrowserState::new(&gs);
    assert_eq!((s.group, s.record, s.pane), (0, Some(0), Pane::Groups));
    assert_eq!(s.shown(&gs), vec![0, 1, 2]);
}

#[test]
fn choosing_a_group_empties_the_search_and_takes_its_first_record() {
    let gs = groups();
    let mut s = BrowserState::new(&gs);
    s.set_search(&gs, "gold");
    s.page_y = 30.0;
    s.choose_group(&gs, 1);
    assert_eq!((s.group, s.record, s.search.as_str(), s.page_y), (1, Some(0), "", 0.0));
}

#[test]
fn the_search_settles_the_record_on_a_match() {
    let gs = groups();
    let mut s = BrowserState::new(&gs);
    s.set_search(&gs, "o");
    assert_eq!(s.shown(&gs), vec![0, 1, 2]);
    s.set_search(&gs, "er");
    assert_eq!(s.shown(&gs), vec![2]);
    assert_eq!(s.record, Some(2));
    assert!(!s.choose_record(&gs, 0));
    s.set_search(&gs, "");
    assert!(s.choose_record(&gs, 1));
    assert_eq!(s.record, Some(1));
    s.set_search(&gs, "zzz");
    assert_eq!(s.record, None);
}

#[test]
fn wide_shows_groups_records_and_the_page() {
    let gs = groups();
    let mut ui = Ui::new(Theme::dark());
    let mut s = BrowserState::new(&gs);
    let (r, l) = frame(&mut ui, &gs, &mut s, WIDE_MIN + 10.0);
    assert!(r.wide);
    assert!(has(&l, "Alpha") && has(&l, "Gold"), "{:?}", texts(&l));
    assert!(has(&l, "7.5 kg"), "{:?}", texts(&l));
}

#[test]
fn narrow_shows_one_pane_and_enter_and_escape_move_between_them() {
    let gs = groups();
    let mut ui = Ui::new(Theme::dark());
    let mut s = BrowserState::new(&gs);
    let w = WIDE_MIN - 100.0;
    let (r, l) = frame(&mut ui, &gs, &mut s, w);
    assert!(!r.wide);
    assert!(has(&l, "Alpha") && !has(&l, "Gold"));
    s.go(Pane::Groups);
    frame(&mut ui, &gs, &mut s, w);
    key(&mut ui, Key::Enter);
    frame(&mut ui, &gs, &mut s, w);
    assert_eq!(s.pane, Pane::Records);
    let (_, l) = frame(&mut ui, &gs, &mut s, w);
    assert!(has(&l, "Gold") && !has(&l, "Beta"), "{:?}", texts(&l));
    key(&mut ui, Key::Enter);
    frame(&mut ui, &gs, &mut s, w);
    let (_, l) = frame(&mut ui, &gs, &mut s, w);
    assert_eq!(s.pane, Pane::Page);
    assert!(has(&l, "7.5 kg") && !has(&l, "Gold"), "{:?}", texts(&l));
    key(&mut ui, Key::Escape);
    let (_, l) = frame(&mut ui, &gs, &mut s, w);
    assert_eq!(s.pane, Pane::Records);
    assert!(has(&l, "Gold"));
    key(&mut ui, Key::Escape);
    frame(&mut ui, &gs, &mut s, w);
    let (_, l) = frame(&mut ui, &gs, &mut s, w);
    assert_eq!(s.pane, Pane::Groups);
    assert!(has(&l, "Beta") && !has(&l, "Gold"));
}

#[test]
fn down_in_the_records_moves_to_the_next_record() {
    let gs = groups();
    let mut ui = Ui::new(Theme::dark());
    let mut s = BrowserState::new(&gs);
    let w = WIDE_MIN + 10.0;
    s.go(Pane::Records);
    frame(&mut ui, &gs, &mut s, w);
    key(&mut ui, Key::Down);
    let (r, _) = frame(&mut ui, &gs, &mut s, w);
    assert_eq!(s.record, Some(1));
    assert!(r.changed);
}

struct Shown {
    ui: Ui,
    gs: Vec<Group>,
    s: BrowserState,
    size: (u32, u32),
}

impl App for Shown {
    fn start(&mut self, _: &mut dyn Gfx) {}
    fn event(&mut self, e: Event) -> bool {
        if let Event::Resized { width_px, height_px, .. } = e {
            self.size = (width_px, height_px);
        }
        true
    }
    fn frame(&mut self, gfx: &mut dyn Gfx, _: f32) -> bool {
        let (w, h) = self.size;
        self.ui.begin_frame(Vec2::new(w as f32, h as f32));
        let (gs, s) = (&self.gs, &mut self.s);
        let body = Style { column: true, w: Dim::Pct(100.0), h: Dim::Pct(100.0), ..Style::default() };
        self.ui.node("body", body, |ui| {
            ui.record_browser("browser", gs, s, words());
        });
        let list = self.ui.end_frame().clone();
        gfx.begin(self.ui.theme().ground);
        gfx.draw_list(&list);
        gfx.end();
        false
    }
}

fn picture(width: u32, height: u32, pane: Pane, name: &str) {
    let gs = groups();
    let mut s = BrowserState::new(&gs);
    s.pane = pane;
    let mut app = Shown { ui: Ui::new(Theme::dark()), gs, s, size: (width, height) };
    let rgba = mere_win32::shot(&mut app, width, height, 1.0).expect("offscreen frame");
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, mere_png::encode(width, height, &rgba)).unwrap();
    println!("wrote {}", path.display());
    assert!(rgba.chunks(4).any(|p| p != &rgba[..4]), "the picture is uniform");
}

#[test]
fn pictures_of_the_browser_wide_and_narrow() {
    picture(1280, 720, Pane::Groups, "record_browser_wide.png");
    picture(600, 720, Pane::Page, "record_browser_narrow.png");
}
