//! The record browser: groups, the records of the chosen group under a search, and the chosen record's page, over a
//! generic model the application fills with its own words. Wide, three columns; narrow, one pane at a time, so that
//! the person reads at the same size either way and the keys (Enter forward, Escape back) carry them along.

use mere_app::Key;
use mere_layout::{Dim, Edges, Style};
use mere_math::Vec2;

use crate::field::Typed;
use crate::search_list::{SearchItem, SearchListOpts, matching};
use crate::text::{TextLook, Tone};
use crate::tokens::{GAP, GAP_WIDE, INSET_TIGHT};
use crate::ui::Ui;
use crate::widgets::ActionLook;

/// One property of a record, every text already worded by the application.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Property {
    pub name: String,
    pub value: String,
    pub unit: Option<String>,
    pub origin: String,
    pub checked: Option<String>,
}

/// One record: its name, an optional one-line summary, its properties, and the line that says when it was checked (worded by the application, empty for none).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Record {
    pub name: String,
    pub line: Option<String>,
    pub properties: Vec<Property>,
    pub checked: String,
}

/// A named group of records; `detail` is shown on the group's row (a count, worded by the application).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    pub name: String,
    pub detail: String,
    pub records: Vec<Record>,
}

/// The words the template shows; the kit holds none of its own.
#[derive(Copy, Clone, Debug, Default)]
pub struct BrowserWords<'a> {
    pub groups: &'a str,
    pub search: &'a str,
    pub properties: &'a str,
    pub no_match: &'a str,
    pub no_line: &'a str,
    pub no_properties: &'a str,
    pub no_record: &'a str,
    pub back: &'a str,
}

/// Which pane has the keyboard; on a narrow window, the one pane shown.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum Pane {
    #[default]
    Groups,
    Records,
    Page,
}

/// What the caller keeps between frames.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BrowserState {
    pub group: usize,
    pub record: Option<usize>,
    pub search: String,
    pub pane: Pane,
    pub groups_y: f32,
    pub list_y: f32,
    pub page_y: f32,
    focus_pending: bool,
}

pub const GROUPS_W: f32 = crate::tokens::BROWSER_GROUPS_W;
pub const RECORDS_W: f32 = crate::tokens::BROWSER_RECORDS_W;
pub const PAGE_MIN: f32 = crate::tokens::BROWSER_PAGE_MIN;
/// Below this width the template shows one pane at a time.
pub const WIDE_MIN: f32 = GROUPS_W + RECORDS_W + PAGE_MIN + 4.0 * GAP_WIDE;

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct BrowserResp {
    /// The chosen group or record changed this frame.
    pub changed: bool,
    pub wide: bool,
}

fn record_items(groups: &[Group], group: usize) -> Vec<SearchItem<'_>> {
    groups.get(group).map(|g| g.records.iter().map(|r| SearchItem { label: &r.name, detail: "" }).collect()).unwrap_or_default()
}

impl BrowserState {
    /// The first group and its first record, the groups pane.
    pub fn new(groups: &[Group]) -> BrowserState {
        let mut s = BrowserState::default();
        s.record = s.shown(groups).first().copied();
        s
    }

    /// Chooses group i: the search is emptied, the first record chosen, the scrolls reset.
    pub fn choose_group(&mut self, groups: &[Group], i: usize) {
        self.group = i;
        self.search.clear();
        self.list_y = 0.0;
        self.page_y = 0.0;
        self.record = self.shown(groups).first().copied();
    }

    /// Sets the search; the record settles on the first match when the search leaves it out.
    pub fn set_search(&mut self, groups: &[Group], text: &str) {
        self.search = text.to_string();
        self.settle(groups);
    }

    /// Chooses record i of the current group when it matches the search; false otherwise.
    pub fn choose_record(&mut self, groups: &[Group], i: usize) -> bool {
        if !self.shown(groups).contains(&i) {
            return false;
        }
        if self.record != Some(i) {
            self.page_y = 0.0;
        }
        self.record = Some(i);
        true
    }

    /// Indices of the current group's records that match the search.
    pub fn shown(&self, groups: &[Group]) -> Vec<usize> {
        matching(&record_items(groups, self.group), &self.search)
    }

    /// Moves the keyboard to a pane (and, on a narrow window, shows it); the pane's list takes the keyboard on the next frame.
    pub fn go(&mut self, pane: Pane) {
        self.pane = pane;
        self.focus_pending = true;
    }

    fn settle(&mut self, groups: &[Group]) {
        let shown = self.shown(groups);
        if !self.record.is_some_and(|r| shown.contains(&r)) {
            self.record = shown.first().copied();
            self.page_y = 0.0;
        }
    }
}

fn column(w: Dim) -> Style {
    Style { column: true, w, shrink: 0.0, min_h: Dim::Px(0.0), ..Style::default() }
}

fn heading(ui: &mut Ui, key: &str, text: &str) {
    ui.node(key, Style { pad: Edges::new(INSET_TIGHT, 0.0, GAP, 0.0), ..Style::default() }, |ui| ui.paragraph(text, TextLook::heading()));
}

fn back_action(ui: &mut Ui, words: &BrowserWords, state: &mut BrowserState, to: Pane) {
    ui.node("backRow", Style { pad: Edges::new(0.0, 0.0, GAP, 0.0), ..Style::default() }, |ui| {
        if ui.action("back", words.back, ActionLook::Plain).clicked {
            state.go(to);
        }
    });
}

fn page(ui: &mut Ui, groups: &[Group], state: &mut BrowserState, words: &BrowserWords) {
    let record = groups.get(state.group).and_then(|g| state.record.and_then(|r| g.records.get(r)));
    let mut y = state.page_y;
    ui.panel_scroll("page", &mut y, |ui| {
        let Some(record) = record else {
            ui.paragraph(words.no_record, TextLook::body(Tone::Muted));
            return;
        };
        heading(ui, "title", &record.name);
        ui.node("line", Style { column: true, pad: Edges::new(0.0, 0.0, GAP, 0.0), ..Style::default() }, |ui| match &record.line {
            Some(line) => ui.paragraph(line, TextLook::body(Tone::Text)),
            None => ui.paragraph(words.no_line, TextLook::body(Tone::Muted)),
        });
        ui.titled_group("properties", words.properties, |_| {}, |ui| {
            if record.properties.is_empty() {
                ui.paragraph(words.no_properties, TextLook::body(Tone::Muted));
            }
            for (i, p) in record.properties.iter().enumerate() {
                let block = Style { column: true, pad: Edges::new(INSET_TIGHT, 0.0, INSET_TIGHT, 0.0), ..Style::default() };
                ui.node(&format!("property{i}"), block, |ui| {
                    ui.paragraph(&p.name, TextLook::body(Tone::Muted));
                    let value = match &p.unit {
                        Some(unit) => format!("{} {unit}", p.value),
                        None => p.value.clone(),
                    };
                    ui.paragraph(&value, TextLook::body(Tone::Text));
                    let origin = match &p.checked {
                        Some(checked) => format!("{}, {checked}", p.origin),
                        None => p.origin.clone(),
                    };
                    ui.paragraph(&origin, TextLook::body(Tone::Muted));
                });
            }
        });
        if !record.checked.is_empty() {
            ui.node("checked", Style { pad: Edges::new(GAP_WIDE, 0.0, 0.0, 0.0), ..Style::default() }, |ui| ui.paragraph(&record.checked, TextLook::body(Tone::Muted)));
        }
    });
    state.page_y = y;
}

impl Ui {
    /// The record browser: groups, the records of the chosen group under a search, and the chosen record's page. Wide: three columns. Narrow: one pane at a time, Enter goes forward and Escape (or the back action) goes back.
    pub fn record_browser(&mut self, key: &str, groups: &[Group], state: &mut BrowserState, words: BrowserWords) -> BrowserResp {
        let wide = self.size.x >= WIDE_MIN;
        let before = (state.group, state.record);

        if state.pane == Pane::Page && !self.menu_open() {
            let mut back = false;
            self.typed.retain(|t| {
                let escape = matches!(t, Typed::Key(Key::Escape, _));
                back |= escape;
                !escape
            });
            if back {
                state.go(Pane::Records);
            }
        }
        if state.group >= groups.len() && !groups.is_empty() {
            state.group = groups.len() - 1;
        }
        state.settle(groups);

        let pending = std::mem::take(&mut state.focus_pending);
        let shown_pane = state.pane;
        let show = |pane: Pane| wide || shown_pane == pane;
        let focus_on = |pane: Pane| pending && shown_pane == pane;

        let mut style = Style { grow: 1.0, min_h: Dim::Px(0.0), pad: Edges::new(0.0, GAP_WIDE, GAP_WIDE, GAP_WIDE), gap: Vec2::new(GAP_WIDE, 0.0), ..Style::default() };
        if !wide {
            style.column = true;
            style.gap = Vec2::new(0.0, GAP_WIDE);
        }
        let side = |w: f32| if wide { column(Dim::Px(w)) } else { Style { grow: 1.0, ..column(Dim::Pct(100.0)) } };

        self.node(key, style, |ui| {
            if show(Pane::Groups) {
                ui.node("groupsColumn", side(GROUPS_W), |ui| {
                    heading(ui, "groupsTitle", &words.groups.to_uppercase());
                    let items: Vec<SearchItem> = groups.iter().map(|g| SearchItem { label: &g.name, detail: &g.detail }).collect();
                    let mut chosen = if groups.is_empty() { None } else { Some(state.group) };
                    let mut scratch = String::new();
                    let opts = SearchListOpts { field: false, focus: focus_on(Pane::Groups), no_match: "", placeholder: "" };
                    let r = ui.search_list("groups", &items, &mut scratch, &mut chosen, &mut state.groups_y, opts);
                    if let Some(i) = chosen.filter(|&i| i != state.group) {
                        state.choose_group(groups, i);
                    }
                    if r.opened {
                        state.go(Pane::Records);
                    }
                });
            }
            if show(Pane::Records) {
                ui.node("recordsColumn", side(RECORDS_W), |ui| {
                    if !wide {
                        back_action(ui, &words, state, Pane::Groups);
                        if let Some(g) = groups.get(state.group) {
                            heading(ui, "groupTitle", &g.name);
                        }
                    }
                    let items = record_items(groups, state.group);
                    let opts = SearchListOpts { field: true, placeholder: words.search, no_match: words.no_match, focus: focus_on(Pane::Records) };
                    let r = ui.search_list("records", &items, &mut state.search, &mut state.record, &mut state.list_y, opts);
                    if r.chosen_changed {
                        state.page_y = 0.0;
                    }
                    if r.opened {
                        state.go(Pane::Page);
                    }
                    if r.back {
                        state.go(Pane::Groups);
                    }
                });
            }
            if show(Pane::Page) {
                let page_style = if wide { Style { grow: 1.0, ..column(Dim::Auto) } } else { Style { grow: 1.0, ..column(Dim::Pct(100.0)) } };
                ui.node("pageColumn", page_style, |ui| {
                    if !wide {
                        back_action(ui, &words, state, Pane::Records);
                    }
                    page(ui, groups, state, &words);
                });
            }
        });

        if !wide && state.pane != shown_pane {
            self.redraw = true;
        }
        BrowserResp { changed: before != (state.group, state.record), wide }
    }
}
