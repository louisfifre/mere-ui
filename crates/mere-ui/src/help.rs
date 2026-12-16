
use std::sync::OnceLock;

use mere_app::Cursor;
use mere_draw::{Cmd, Weight};
use mere_log::observe;
use mere_math::{Rect, Vec2};
use mere_layout::{Align, Dim, Edges, Insets, Margin, Position, Style};

use crate::icon::Icon;
use crate::id::Id;
use crate::text::{TextLook, Tone, half_leading, wrap_lines};
use crate::tokens::{FRAME, GAP, GAP_TIGHT, ICON, INSET, INSET_TIGHT};
use crate::ui::{Resp, Ui};

pub const HELP_MARK_W: f32 = ICON;
const MARK_IN: f32 = INSET_TIGHT;

const CROSS: &str = "M2 2h1v1h-1zM9 2h1v1h-1zM3 3h1v1h-1zM8 3h1v1h-1zM4 4h1v1h-1zM7 4h1v1h-1zM5 5h1v1h-1zM6 5h1v1h-1z\
M6 6h1v1h-1zM5 6h1v1h-1zM7 7h1v1h-1zM4 7h1v1h-1zM8 8h1v1h-1zM3 8h1v1h-1zM9 9h1v1h-1zM2 9h1v1h-1z";
pub const SMALL_ICON: f32 = crate::tokens::ICON_SMALL;

fn cross_icon() -> &'static Icon {
    static ICON: OnceLock<Icon> = OnceLock::new();
    ICON.get_or_init(|| {
        Icon::parse(CROSS, SMALL_ICON).unwrap_or_else(|e| {
            observe!(Error, "the help's cross: {e}");
            Icon { grid: SMALL_ICON, figures: Vec::new() }
        })
    })
}

#[derive(Copy, Clone, Debug)]
pub struct HelpText<'a> {
    pub title: &'a str,
    pub hint: &'a str,
    pub facts: &'a str,
}

#[derive(Copy, Clone, Debug)]
pub struct HelpResp {
    pub panel: Id,
    pub title: Id,
    pub close: Id,
    pub hint: Id,
    pub facts: Option<Id>,
    pub closed: bool,
}

pub fn help_anchor() -> Style {
    Style { column: true, shrink: 0.0, position: Position::Relative, ..Style::default() }
}

pub fn help_label(label: &str, room: f32) -> (Style, Vec2) {
    let body = TextLook::body(Tone::Text);
    let lines = wrap_lines(label, body, room);
    let w = lines.iter().map(|l| body.width(l)).fold(0.0, f32::max);
    let last = lines.last().map_or(0.0, |l| body.width(l));
    let mark = Vec2::new(last + GAP_TIGHT, (lines.len().max(1) - 1) as f32 * body.line);
    (Style { column: true, w: Dim::Px(w), shrink: 0.0, ..Style::default() }, mark)
}

impl Ui {
    pub fn help_mark(&mut self, mark: &str, at: Vec2, row: bool, open: bool) -> Resp {
        let look = TextLook::body(Tone::Muted);
        let t = *self.theme();
        let style = Style {
            position: Position::Absolute,
            inset: Insets { left: Dim::Px(at.x), top: Dim::Px(at.y), ..Insets::default() },
            w: Dim::Px(HELP_MARK_W),
            h: Dim::Px(look.line),
            ..Style::default()
        };
        self.canvas("help", style, |ui, r| {
            let lit = r.hovered || r.held;
            if lit {
                ui.want_cursor(Cursor::Hand);
            }
            if !(row || lit || open) {
                return Vec::new();
            }
            let color = if lit || open { t.text } else { t.muted };
            vec![Cmd::Text { at: Vec2::new(MARK_IN, half_leading(look)), text: mark.to_string(), size: look.size, color, weight: look.weight }]
        })
    }

    pub fn small_icon(&mut self, key: &str, icon: &Icon, line: f32, margin: Margin) -> Resp {
        let t = *self.theme();
        let style = Style { w: Dim::Px(HELP_MARK_W), h: Dim::Px(line), shrink: 0.0, margin, ..Style::default() };
        self.canvas(key, style, |ui, r| {
            let lit = r.hovered || r.held;
            if lit {
                ui.want_cursor(Cursor::Hand);
            }
            let at = Rect::new(((HELP_MARK_W - SMALL_ICON) / 2.0).floor(), ((line - SMALL_ICON) / 2.0).floor(), SMALL_ICON, SMALL_ICON);
            vec![Cmd::Shape { rect: at, grid: icon.grid, figures: icon.figures.clone(), color: if lit { t.text } else { t.muted }, crisp: true }]
        })
    }

    pub fn help_panel(&mut self, key: &str, row: Id, text: HelpText) -> HelpResp {
        let title_look = TextLook { weight: Weight::SemiBold, ..TextLook::body(Tone::Text) };
        let hint_look = TextLook::body(Tone::Muted);
        let facts_look = TextLook::small(Tone::Muted);
        let pad = FRAME + INSET;
        let raise = self.rect(row).map_or(0.0, |r| {
            let inner = r.w - 2.0 * pad;
            let lines = |s: &str, look: TextLook, w: f32| wrap_lines(s, look, w).len().max(1) as f32 * look.line;
            let head = lines(text.title, title_look, inner - GAP - HELP_MARK_W).max(title_look.line);
            let facts_h = if text.facts.is_empty() { 0.0 } else { GAP_TIGHT + lines(text.facts, facts_look, inner) };
            let h = 2.0 * pad + head + GAP_TIGHT + lines(text.hint, hint_look, inner) + facts_h;
            (r.y + h - self.size().y).max(0.0).ceil()
        });
        let zero = Dim::Px(0.0);
        let style = Style {
            position: Position::Absolute,
            inset: Insets { left: zero, right: zero, top: Dim::Px(-raise), ..Insets::default() },
            column: true,
            pad: Edges::new(pad, pad, pad, pad),
            gap: Vec2::new(0.0, GAP_TIGHT),
            ..Style::default()
        };
        let mut resp = HelpResp { panel: Id::ROOT, title: Id::ROOT, close: Id::ROOT, hint: Id::ROOT, facts: None, closed: false };
        resp.panel = self.overlay(key, style, |ui| {
            ui.node("head", Style { align_items: Align::Start, gap: Vec2::new(GAP, 0.0), ..Style::default() }, |ui| {
                let title = Style { column: true, grow: 1.0, shrink: 1.0, basis: Dim::Px(0.0), min_w: Dim::Px(0.0), ..Style::default() };
                resp.title = ui.node("title", title, |ui| ui.paragraph(text.title, title_look));
                let r = ui.small_icon("close", cross_icon(), title_look.line, Margin::default());
                resp.close = r.id;
                resp.closed = r.clicked;
            });
            resp.hint = ui.node("text", Style { column: true, ..Style::default() }, |ui| ui.paragraph(text.hint, hint_look));
            if !text.facts.is_empty() {
                resp.facts = Some(ui.node("facts", Style { column: true, ..Style::default() }, |ui| ui.paragraph(text.facts, facts_look)));
            }
        });
        resp
    }
}
