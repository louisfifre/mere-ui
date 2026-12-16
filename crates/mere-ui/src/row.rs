
use mere_app::Cursor;
use mere_math::Color;
use mere_layout::{Align, Dim, Display, Edges, Style, Track, Tracks};
use mere_math::Vec2;

use crate::scroll::THUMB_W;
use crate::selector::{MARK_SIZE, MarkOpts, Selector};
use crate::text::{BODY_LINE, TextLook, Tone, XHEIGHT_EM, baseline};
use crate::tokens::{FRAME, GAP, INSET, INSET_TIGHT};
use crate::ui::{Paint, Resp, Ui};

pub const LIST_ROW: f32 = BODY_LINE + 2.0 * INSET_TIGHT;
pub const LIST_PAD: f32 = FRAME + INSET_TIGHT;
pub const INDICATOR_W: f32 = THUMB_W;

#[derive(Copy, Clone, Debug, Default)]
pub struct SelectionRow<'a> {
    pub label: &'a str,
    pub detail: &'a str,
    pub detail_tail: &'a str,
    pub selector: Selector,
    pub selected: bool,
    pub disabled: bool,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct ImmediateRow<'a> {
    pub label: &'a str,
    pub detail: &'a str,
    pub detail_tail: &'a str,
    pub selected: bool,
    pub disabled: bool,
}

enum Lead {
    Selector(Selector, bool, MarkOpts),
    Indicator(Color),
    Empty,
}

struct Texts<'a> {
    label: &'a str,
    detail: &'a str,
    tail: &'a str,
    color: Color,
    muted: Color,
    underline: bool,
}

fn grid() -> Style {
    let cols = [Track::Px(MARK_SIZE), Track::MinMaxFr0(1.0)];
    Style { display: Display::Grid, cols: Tracks::new(&cols), gap: Vec2::new(GAP, 0.0), align_items: Align::Start, pad: Edges::vh(INSET_TIGHT, INSET), ..Style::default() }
}

fn lead_drop(look: TextLook, h: f32) -> f32 {
    (baseline(look) - XHEIGHT_EM * look.size / 2.0 - h / 2.0).round()
}

impl Ui {
    fn row(&mut self, key: &str, id: crate::id::Id, fill: Option<Color>, lead: Lead, texts: Texts) {
        let body = TextLook::body(Tone::Text);
        if self.menu_rows.is_some() {
            let status = TextLook::status(Tone::Muted);
            let detail = match (texts.detail.is_empty(), texts.tail.is_empty()) {
                (false, false) => status.width(&format!("{} \u{b7} {}", texts.detail, texts.tail)),
                _ => status.width(texts.detail) + status.width(texts.tail),
            };
            let want = 2.0 * INSET + MARK_SIZE + GAP + body.width(texts.label).max(detail);
            self.menu_want = self.menu_want.max(want);
        }
        self.open(key, id, grid(), Paint::Box { fill, frame: None });
        let cell = Style { pad: Edges::new(lead_drop(body, MARK_SIZE), 0.0, 0.0, 0.0), ..Style::default() };
        match lead {
            Lead::Selector(kind, selected, opts) => {
                self.node("lead", cell, |ui| ui.selector_mark(kind, selected, opts));
            }
            Lead::Indicator(color) => {
                let bar = Style { w: Dim::Px(INDICATOR_W), h: Dim::Px(MARK_SIZE), shrink: 0.0, ..Style::default() };
                self.node("lead", cell, |ui| ui.fill(bar, color));
            }
            Lead::Empty => {
                self.add("lead", Style::default(), Paint::None);
            }
        }
        self.add_ellipsis(texts.label, body, texts.color, texts.underline);
        if !texts.detail.is_empty() || !texts.tail.is_empty() {
            self.add("under", Style::default(), Paint::None);
            self.detail_line(texts.detail, texts.tail, texts.muted);
        }
        self.close();
    }

    pub fn selection_row(&mut self, key: &str, row: SelectionRow) -> Resp {
        let id = self.key(key);
        let mut resp = self.interact(id, row.disabled, Cursor::Hand);
        let focused = self.focusable(&resp, row.disabled);
        resp.clicked |= self.row_keys(id, focused);
        if resp.clicked {
            self.redraw = true;
        }
        let t = *self.theme();
        let off = |c| t.disabled_if(c, row.disabled);
        let mark = MarkOpts { disabled: row.disabled, lit: resp.hovered || resp.held, on_selection: focused };
        let texts = Texts { label: row.label, detail: row.detail, tail: row.detail_tail, color: off(if focused { t.select_text } else { t.text }), muted: off(t.muted), underline: false };
        self.row(key, id, focused.then_some(t.select), Lead::Selector(row.selector, row.selected, mark), texts);
        resp
    }

    pub fn action_row(&mut self, key: &str, text: &str) -> Resp {
        let id = self.key(key);
        let mut resp = self.interact(id, false, Cursor::Hand);
        let focused = self.focusable(&resp, false);
        resp.clicked |= self.row_keys(id, focused);
        let t = *self.theme();
        let texts = Texts { label: text, detail: "", tail: "", color: if focused { t.select_text } else { t.text }, muted: t.muted, underline: resp.hovered };
        self.row(key, id, focused.then_some(t.select), Lead::Empty, texts);
        resp
    }

    pub fn immediate_row(&mut self, key: &str, row: ImmediateRow) -> Resp {
        let id = self.key(key);
        let mut resp = self.interact(id, row.disabled, Cursor::Hand);
        let focused = self.focusable(&resp, row.disabled);
        resp.clicked |= self.row_keys(id, focused);
        if resp.clicked {
            self.redraw = true;
        }
        let t = *self.theme();
        let off = |c| t.disabled_if(c, row.disabled);
        let lit = resp.hovered || resp.held || row.selected;
        let fill = if focused { Some(t.select) } else if lit { Some(off(t.tint())) } else { None };
        let ink = if focused { t.select_text } else { t.text };
        let lead = if row.selected { Lead::Indicator(off(ink)) } else { Lead::Empty };
        let texts = Texts { label: row.label, detail: row.detail, tail: row.detail_tail, color: off(ink), muted: off(t.muted), underline: false };
        self.row(key, id, fill, lead, texts);
        resp
    }
}
