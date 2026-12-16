
use mere_math::Color;
use mere_layout::{Align, Dim, Edges, Margin, NodeId, Side, Style};

use crate::id::Id;
use crate::text::{TextLook, Tone};
use crate::tokens::{FRAME, GAP, INSET, INSET_TIGHT};
use crate::ui::{CHEVRON, Paint, Ui};

#[derive(Copy, Clone, Debug)]
pub(crate) struct LineLook {
    pub height: f32,
    pub disabled: bool,
    pub focused: bool,
    pub up: bool,
}

impl Ui {
    pub(crate) fn add_chevron(&mut self, at_end: bool, color: Color, up: bool) {
        self.add("chevron_gap", Style { w: Dim::Px(GAP), shrink: 0.0, ..Style::default() }, Paint::None);
        let left = if at_end { Side::Auto } else { Side::Px(0.0) };
        let style = Style { w: Dim::Px(CHEVRON.x), h: Dim::Px(CHEVRON.y), shrink: 0.0, margin: Margin { left, ..Margin::default() }, ..Style::default() };
        self.add("chevron", style, Paint::Chevron { color, up });
    }

    pub(crate) fn menu_line(&mut self, key: &str, id: Id, text: &str, look: LineLook) -> NodeId {
        let t = *self.theme();
        let fade = |c| t.disabled_if(c, look.disabled);
        let frame = fade(if look.focused { t.text } else { t.edge });
        let style = Style {
            w: Dim::Pct(100.0),
            h: Dim::Px(look.height),
            pad: Edges::new(FRAME, FRAME + INSET_TIGHT, FRAME, FRAME + INSET),
            align_items: Align::Center,
            ..Style::default()
        };
        let node = self.open(key, id, style, Paint::Box { fill: None, frame: Some(frame) });
        self.add_ellipsis(text, TextLook::body(Tone::Text), fade(t.text), false);
        self.add_chevron(true, fade(t.text), look.up);
        self.close();
        node
    }

    pub(crate) fn detail_line(&mut self, detail: &str, tail: &str, color: Color) {
        if detail.is_empty() && tail.is_empty() {
            return;
        }
        let look = TextLook::status(Tone::Muted);
        self.node("detail", Style { min_w: Dim::Px(0.0), ..Style::default() }, |ui| {
            let lead = match (detail.is_empty(), tail.is_empty()) {
                (false, false) => format!("{detail} \u{b7} "),
                (false, true) => detail.to_string(),
                _ => String::new(),
            };
            if !lead.is_empty() {
                ui.add_text(&lead, look, color, false, Style { shrink: 0.0, ..Style::default() });
            }
            if !tail.is_empty() {
                ui.add_ellipsis_start(tail, look, color);
            }
        });
    }
}
