
use mere_layout::{Align, Dim, Edges, Position, Style, Track, Tracks};
use mere_math::Vec2;

use crate::help::{HELP_MARK_W, HelpResp, HelpText, help_anchor, help_label};
use crate::id::Id;
use crate::text::{TextLook, Tone};
use crate::tokens::{GAP, GAP_TIGHT, INSET_HAIR};
use crate::ui::{Resp, Ui};

#[derive(Copy, Clone, Debug, Default)]
pub struct ValueRow<'a> {
    pub label: &'a str,
    pub note: &'a str,
    pub mark: &'a str,
    pub width: f32,
    pub control_w: f32,
    pub gutter: f32,
}

#[derive(Copy, Clone, Debug)]
pub struct ValueResp {
    pub row: Id,
    pub label: Id,
    pub mark: Resp,
    pub note: Option<Id>,
    pub help: Option<HelpResp>,
}

pub fn value_grid(control_w: f32, gutter: f32) -> Style {
    Style {
        display: mere_layout::Display::Grid,
        cols: Tracks::new(&[Track::MinMaxFr0(1.0), Track::Auto, Track::Px(control_w)]),
        gap: Vec2::new(GAP, 0.0),
        align_items: Align::Center,
        pad: Edges::new(INSET_HAIR, gutter, INSET_HAIR, 0.0),
        ..Style::default()
    }
}

impl Ui {
    pub fn value_row(&mut self, key: &str, row: ValueRow, help: Option<HelpText>, control: impl FnOnce(&mut Ui)) -> ValueResp {
        let body = TextLook::body(Tone::Text);
        let muted = TextLook::body(Tone::Muted);
        let note_w = if row.note.is_empty() { 0.0 } else { muted.width(row.note) };
        let room = row.width - row.gutter - 2.0 * GAP - row.control_w - GAP_TIGHT - HELP_MARK_W - note_w;
        let open = help.is_some();
        let mut out = None;
        self.node(&format!("{key}Place"), help_anchor(), |ui| {
            let (mut label, mut mark, mut note) = (Id::ROOT, None, None);
            let id = ui.hover_area(key, value_grid(row.control_w, row.gutter), |ui, over| {
                let name = Style { position: Position::Relative, min_w: Dim::Px(0.0), ..Style::default() };
                let (place, at) = help_label(row.label, room);
                ui.node("name", name, |ui| {
                    label = ui.node("label", place, |ui| ui.paragraph(row.label, body));
                    mark = Some(ui.help_mark(row.mark, at, over.is_some(), open));
                });
                let n = ui.node("note", Style::default(), |ui| ui.text(row.note, muted));
                note = (!row.note.is_empty()).then_some(n);
                control(ui);
            });
            let help = help.map(|text| ui.help_panel(&format!("{key}Help"), id, text));
            out = Some(ValueResp { row: id, label, mark: mark.expect("the mark is built"), note, help });
        });
        out.expect("the row is built")
    }
}
