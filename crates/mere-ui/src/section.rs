
use mere_layout::{Align, Edges, Margin, Side, Style};
use mere_math::Vec2;

use crate::fold::{body_style, container_style, head_style};
use crate::id::Id;
use crate::rule::Rule;
use crate::text::TextLook;
use crate::tokens::GAP_WIDE;
use crate::ui::Ui;

pub const ACTIONS_GAP: f32 = GAP_WIDE;

impl Ui {
    pub fn section(&mut self, key: &str, title: &str, actions: impl FnOnce(&mut Ui), body: impl FnOnce(&mut Ui)) -> Id {
        let t = *self.theme();
        self.node(key, container_style(), |ui| {
            ui.rule(Rule::Section, Edges::default());
            ui.node("head", head_style(Align::Center), |ui| {
                ui.add_text(&title.to_uppercase(), TextLook::heading(), t.text, false, Style::default());
                let end = Style { align_items: Align::Center, gap: Vec2::new(ACTIONS_GAP, 0.0), shrink: 0.0, margin: Margin { left: Side::Auto, ..Margin::default() }, ..Style::default() };
                ui.node("actions", end, actions);
            });
            ui.node("body", body_style(), body);
        })
    }
}

