
use mere_layout::{Dim, Edges, Margin, Side, Style};

use crate::tokens::FRAME;
use crate::ui::{Paint, Ui};

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Rule {
    Section,
    #[default]
    Separator,
}

impl Ui {
    pub fn rule(&mut self, kind: Rule, around: Edges) {
        let t = *self.theme();
        let color = match kind {
            Rule::Section => t.edge,
            Rule::Separator => t.line,
        };
        let margin = Margin { left: Side::Px(around.left), top: Side::Px(around.top), right: Side::Px(around.right), bottom: Side::Px(around.bottom) };
        let style = Style { h: Dim::Px(FRAME), shrink: 0.0, margin, ..Style::default() };
        self.add("rule", style, Paint::Box { fill: Some(color), frame: None });
    }
}
