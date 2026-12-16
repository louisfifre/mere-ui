
use mere_app::Cursor;
use mere_math::Color;
use mere_layout::{Align, Dim, Display, Edges, Margin, NodeId, Position, Side, Style, Track, Tracks};
use mere_math::Vec2;

use crate::id::Id;
use crate::text::{TextLook, Tone};
use crate::theme::mix;
use crate::tokens::*;
use crate::ui::{Paint, Resp, Ui};

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum TabLook {
    Strip,
    Choice,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct TabOpts {
    pub pressed: bool,
    pub disabled: bool,
}

pub fn strip_style() -> Style {
    Style { align_items: Align::Stretch, pad: Edges::new(0.0, 0.0, 0.0, FRAME), ..Style::default() }
}

pub fn choice_style() -> Style {
    Style { gap: Vec2::new(GAP_TIGHT, 0.0), align_items: Align::Baseline, ..Style::default() }
}

pub fn details_style() -> Style {
    Style {
        display: Display::Grid,
        cols: Tracks::new(&[Track::MinMaxFr0(1.0); 3]),
        pad: Edges::new(0.0, 0.0, 0.0, FRAME),
        gap: Vec2::new(GAP_TIGHT, GAP_TIGHT),
        align_items: Align::Stretch,
        ..Style::default()
    }
}

fn overlap() -> Margin {
    Margin { left: Side::Px(-FRAME), ..Margin::default() }
}

impl Ui {
    pub fn tab(&mut self, key: &str, text: &str, look: TabLook, opts: TabOpts) -> Resp {
        let (resp, _, _) = self.tab_open(key, text, look, opts);
        self.close();
        resp
    }

    pub(crate) fn tab_open(&mut self, key: &str, text: &str, look: TabLook, opts: TabOpts) -> (Resp, NodeId, Color) {
        let id = self.key(key);
        let resp = self.interact(id, opts.disabled, Cursor::Hand);
        let (node, word) = self.tab_box(key, id, resp.hovered || resp.held, text, look, opts, overlap());
        (resp, node, word)
    }

    pub(crate) fn tab_box(&mut self, key: &str, id: Id, lit: bool, text: &str, look: TabLook, opts: TabOpts, margin: Margin) -> (NodeId, Color) {
        let t = *self.theme();
        let fade = |c: Color| t.disabled_if(c, opts.disabled);
        let word = if opts.pressed {
            t.on_fill
        } else if lit {
            t.text
        } else {
            t.muted
        };
        let fill = opts.pressed.then_some(fade(t.fill));
        let (style, frame) = match look {
            TabLook::Strip => (
                Style {
                    h: Dim::Px(CONTROL),
                    pad: Edges::vh(FRAME, FRAME + INSET_WIDE),
                    margin,
                    align_items: Align::Center,
                    position: if opts.pressed { Position::Relative } else { Position::Static },
                    ..Style::default()
                },
                Some(fade(if opts.pressed { t.fill } else { t.edge })),
            ),
            TabLook::Choice => (Style { pad: Edges::vh(INSET_HAIR, INSET), ..Style::default() }, None),
        };
        let node = self.open(key, id, style, Paint::Box { fill, frame });
        self.add_text(text, TextLook::body(Tone::Text), fade(word), false, Style::default());
        (node, fade(word))
    }

    pub fn detail_tab(&mut self, key: &str, text: &str, sub: &str, opts: TabOpts) -> Resp {
        let id = self.key(key);
        let resp = self.interact(id, opts.disabled, Cursor::Hand);
        let t = *self.theme();
        let fade = |c: Color| t.disabled_if(c, opts.disabled);
        let style = Style {
            column: true,
            pad: Edges::vh(FRAME + INSET_TIGHT, FRAME + INSET),
            margin: overlap(),
            align_items: Align::Start,
            position: if opts.pressed { Position::Relative } else { Position::Static },
            ..Style::default()
        };
        let fill = opts.pressed.then_some(fade(t.fill));
        let frame = fade(if opts.pressed { t.fill } else { t.edge });
        self.open(key, id, style, Paint::Box { fill, frame: Some(frame) });
        let word = if opts.pressed { t.on_fill } else { t.text };
        self.add_text(text, TextLook::body(Tone::Text), fade(word), false, Style::default());
        let small = TextLook::small(Tone::Text);
        let sub_color = if opts.pressed { mix(t.on_fill, 0.7, t.fill) } else { t.muted };
        if !sub.is_empty() {
            self.add_text(sub, small, fade(sub_color), false, Style::default());
        }
        self.close();
        resp
    }

    pub fn strip_gap(&mut self) {
        self.add("sep", Style { w: Dim::Px(GAP_WIDE), shrink: 0.0, ..Style::default() }, Paint::None);
    }
}
