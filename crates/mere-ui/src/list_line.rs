
use mere_app::Cursor;
use mere_math::{Color, Vec2};
use mere_layout::{Align, Dim, Display, Edges, Justify, Style, Track, Tracks};

use crate::chrome::{IconLook, IconOpts};
use crate::icon::Icon;
use crate::id::Id;
use crate::rule::Rule;
use crate::text::{TextLook, Tone};
use crate::tokens::{GAP, ICON, ICON_SQUARE, INSET_TIGHT, SPACE_48};
use crate::ui::{Paint, Resp, Ui};
use crate::widgets::{ActionLook, ActionOpts};

pub use crate::tokens::{LINE_ACTION_W, LINE_NEW_W};
pub const LINE_END_W: f32 = ICON_SQUARE;

#[derive(Copy, Clone, Debug, Default)]
pub enum LineAction<'a> {
    #[default]
    None,
    Word(&'a str),
    Done(&'a Icon, &'a str),
}

#[derive(Copy, Clone, Debug)]
pub struct LineEnd<'a> {
    pub icon: &'a Icon,
    pub disabled: bool,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct ListLine<'a> {
    pub name: &'a str,
    pub version: &'a str,
    pub detail: &'a str,
    pub note: &'a str,
    pub link: bool,
    pub new_version: &'a str,
    pub action: LineAction<'a>,
    pub action_disabled: bool,
    pub end: Option<LineEnd<'a>>,
}

#[derive(Copy, Clone, Debug)]
pub struct ListLineResp {
    pub line: Id,
    pub name: Resp,
    pub action: Resp,
    pub end: Resp,
}

fn absent(id: Id) -> Resp {
    Resp { id, rect: None, hovered: false, held: false, clicked: false, pressed: false }
}

const TALL: f32 = SPACE_48;

impl Ui {
    pub fn list_line(&mut self, key: &str, line: ListLine) -> ListLineResp {
        let t = *self.theme();
        let (body, small) = (TextLook::body(Tone::Text), TextLook::small(Tone::Muted));
        let two = !line.detail.is_empty();
        let cols = [Track::MinMaxFr0(1.0), Track::Px(LINE_NEW_W), Track::Px(LINE_ACTION_W), Track::Px(LINE_END_W)];
        let grid = Style {
            display: Display::Grid,
            cols: Tracks::new(&cols),
            gap: Vec2::new(GAP, 0.0),
            align_items: Align::Center,
            min_h: Dim::Px(if two { TALL } else { ICON_SQUARE }),
            pad: Edges::vh(if two { INSET_TIGHT } else { 0.0 }, 0.0),
            ..Style::default()
        };
        let mut resp = (absent(Id::ROOT), absent(Id::ROOT), absent(Id::ROOT));
        let id = self.node(key, Style { column: true, ..Style::default() }, |ui| {
            ui.node("cells", grid, |ui| {
                ui.node("who", Style { column: true, min_w: Dim::Px(0.0), ..Style::default() }, |ui| {
                    ui.node("name", Style { align_items: Align::Baseline, gap: Vec2::new(GAP, 0.0), min_w: Dim::Px(0.0), ..Style::default() }, |ui| {
                        let id = ui.key("link");
                        let r = if line.link { ui.interact(id, false, Cursor::Hand) } else { absent(id) };
                        ui.open("link", id, Style { min_w: Dim::Px(0.0), ..Style::default() }, Paint::None);
                        ui.add_ellipsis(line.name, body, t.text, r.hovered || r.held);
                        ui.close();
                        resp.0 = r;
                        if !line.version.is_empty() {
                            ui.add_text(line.version, small, t.muted, false, Style { shrink: 0.0, ..Style::default() });
                        }
                    });
                    if two {
                        ui.add_ellipsis(line.detail, small, t.muted, false);
                    }
                });
                ui.node("new", slot(LINE_NEW_W), |ui| {
                    if !line.new_version.is_empty() {
                        ui.add_text(line.new_version, TextLook::small(Tone::Text), t.text, false, Style::default());
                    }
                });
                ui.node("action", slot(LINE_ACTION_W), |ui| match line.action {
                    LineAction::None => {}
                    LineAction::Word(word) => resp.1 = ui.action_with("do", word, ActionLook::Underlined, ActionOpts { disabled: line.action_disabled, ..ActionOpts::default() }),
                    LineAction::Done(icon, word) => done(ui, icon, word, t.muted),
                });
                ui.node("end", slot(LINE_END_W), |ui| {
                    if let Some(end) = line.end {
                        resp.2 = ui.icon_action("end", end.icon, IconLook::Bare, IconOpts { disabled: end.disabled, ..IconOpts::default() });
                    }
                });
            });
            if !line.note.is_empty() {
                ui.node("note", Style { pad: Edges::new(0.0, 0.0, INSET_TIGHT, 0.0), ..Style::default() }, |ui| ui.paragraph(line.note, TextLook::small(Tone::Muted)));
            }
            ui.rule(Rule::Separator, Edges::default());
        });
        ListLineResp { line: id, name: resp.0, action: resp.1, end: resp.2 }
    }
}

fn slot(w: f32) -> Style {
    Style { w: Dim::Px(w), shrink: 0.0, justify: Justify::End, align_items: Align::Center, ..Style::default() }
}

fn done(ui: &mut Ui, icon: &Icon, word: &str, color: Color) {
    ui.node("done", Style { align_items: Align::Center, gap: Vec2::new(INSET_TIGHT, 0.0), ..Style::default() }, |ui| {
        ui.icon("mark", icon, ICON, color, icon.axis_aligned());
        ui.add_text(word, TextLook::body(Tone::Muted), color, false, Style::default());
    });
}
