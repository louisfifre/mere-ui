
use mere_layout::{Align, Edges, Margin, NodeId, Side, Style};
use mere_math::Vec2;

use crate::id::Id;
use crate::rule::Rule;
use crate::text::TextLook;
use crate::tokens::{GAP, GAP_WIDE, INSET, INSET_TIGHT};
use crate::ui::{Paint, Ui};

#[derive(Copy, Clone, Debug)]
pub struct GroupResp {
    pub group: Id,
    pub head: Id,
}

fn stack() -> Style {
    Style { column: true, shrink: 0.0, ..Style::default() }
}

impl Ui {
    fn follows_group(&self) -> bool {
        let parent = self.stack.last().expect("the root is always open").0;
        matches!((self.last_group, self.tree.children(parent).last()), (Some(g), Some(&last)) if g == last)
    }

    fn group_node(&mut self, key: &str, style: Style, body: impl FnOnce(&mut Ui)) -> (Id, NodeId) {
        let id = self.key(key);
        let node = self.open(key, id, style, Paint::None);
        body(self);
        self.close();
        self.last_group = Some(node);
        (id, node)
    }

    pub fn group(&mut self, key: &str, body: impl FnOnce(&mut Ui)) -> Id {
        if self.follows_group() {
            self.rule(Rule::Separator, Edges::vh(INSET_TIGHT, INSET));
        }
        self.group_node(key, stack(), body).0
    }

    pub fn titled_group(&mut self, key: &str, title: &str, end: impl FnOnce(&mut Ui), body: impl FnOnce(&mut Ui)) -> GroupResp {
        let above = if self.follows_group() { GAP_WIDE } else { INSET_TIGHT };
        let mut head = Id::ROOT;
        let style = Style { pad: Edges::new(above, 0.0, 0.0, 0.0), ..stack() };
        let (group, _) = self.group_node(key, style, |ui| {
            head = ui.node("head", Style { column: true, ..Style::default() }, |ui| {
                let line = Style { align_items: Align::Center, gap: Vec2::new(GAP, 0.0), pad: Edges::new(0.0, 0.0, INSET_TIGHT, 0.0), ..Style::default() };
                ui.node("title", line, |ui| {
                    ui.text(&title.to_uppercase(), TextLook::label());
                    ui.node("end", Style { margin: Margin { left: Side::Auto, ..Margin::default() }, ..Style::default() }, end);
                });
                ui.rule(Rule::Separator, Edges::default());
            });
            ui.node("rows", Style { column: true, pad: Edges::new(INSET_TIGHT, 0.0, 0.0, 0.0), ..Style::default() }, body);
        });
        GroupResp { group, head }
    }
}
