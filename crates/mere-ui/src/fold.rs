
use mere_layout::{Align, Dim, Edges, Margin, Side, Style};
use mere_app::Cursor;
use mere_draw::Weight;
use mere_math::Vec2;

use crate::rule::Rule;
use crate::text::TextLook;
use crate::tokens::{GAP, GAP_WIDE, INSET_HAIR};
use crate::ui::{Paint, Resp, Ui};

#[derive(Copy, Clone, Debug, Default)]
pub struct FoldOpts {
    pub grow: bool,
    pub bare: bool,
}

fn growing(mut s: Style) -> Style {
    s.grow = 1.0;
    s.shrink = 1.0;
    s.basis = Dim::Px(0.0);
    s
}

pub(crate) fn container_style() -> Style {
    Style { column: true, shrink: 0.0, min_h: Dim::Px(0.0), ..Style::default() }
}

pub(crate) fn head_style(align_items: Align) -> Style {
    Style { pad: Edges::vh(GAP, 0.0), align_items, gap: Vec2::new(GAP, 0.0), ..Style::default() }
}

pub(crate) fn body_style() -> Style {
    Style { column: true, gap: Vec2::new(0.0, GAP), pad: Edges::new(INSET_HAIR, 0.0, GAP_WIDE, 0.0), min_h: Dim::Px(0.0), ..Style::default() }
}

impl Ui {
    pub fn fold(&mut self, key: &str, title: &str, open: &mut bool, body: impl FnOnce(&mut Ui)) -> Resp {
        self.fold_with(key, title, open, FoldOpts::default(), body)
    }

    pub fn fold_with(&mut self, key: &str, title: &str, open: &mut bool, opts: FoldOpts, body: impl FnOnce(&mut Ui)) -> Resp {
        let t = *self.theme();
        let id = self.key(key);
        let container_style = container_style();
        let container = self.open(key, id, container_style, Paint::None);
        if !opts.bare {
            self.rule(Rule::Section, Edges::default());
        }

        let head_id = self.key("head");
        let resp = self.interact(head_id, false, Cursor::Hand);
        if resp.clicked {
            *open = !*open;
        }
        if opts.grow && *open {
            self.restyle(container, growing(container_style));
        }

        self.open("head", head_id, head_style(Align::Baseline), Paint::None);
        self.add_text(&title.to_uppercase(), TextLook::heading(), t.text, false, Style::default());
        let sign = TextLook { weight: Weight::Regular, ..TextLook::heading() };
        let sign_color = if resp.hovered || resp.held { t.text } else { t.muted };
        let sign_style = Style { margin: Margin { left: Side::Auto, ..Margin::default() }, ..Style::default() };
        self.add_text(if *open { "\u{2212}" } else { "+" }, sign, sign_color, false, sign_style);
        self.close();

        if *open {
            let b = self.key("body");
            let mut style = body_style();
            if opts.grow {
                style = growing(style);
            }
            self.open("body", b, style, Paint::None);
            body(self);
            self.close();
        }
        self.close();
        resp
    }
}
