
use mere_app::Cursor;
use mere_draw::Cmd;
use mere_math::{Color, Rect, Vec2};
use mere_layout::{Align, Dim, Style};

use crate::text::{TextLook, Tone};
use crate::tokens::{CONTROL_COMPACT, FRAME, GAP, SWATCH};
use crate::ui::{Paint, Resp, Ui};

pub const MARK_SIZE: f32 = SWATCH;
const CHECK: [(f32, f32); 7] = [(9.0, 3.0), (8.0, 4.0), (7.0, 5.0), (6.0, 6.0), (5.0, 7.0), (4.0, 6.0), (3.0, 5.0)];
const DOT: f32 = crate::tokens::SELECTOR_DOT;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub enum Selector {
    Single,
    #[default]
    Multiple,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct MarkOpts {
    pub disabled: bool,
    pub lit: bool,
    pub on_selection: bool,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct SelectorOpts {
    pub disabled: bool,
}

impl Selector {
    pub fn radius(self) -> f32 {
        match self {
            Selector::Single => MARK_SIZE / 2.0,
            Selector::Multiple => 0.0,
        }
    }
}

fn inside(x: f32, y: f32, at: f32, side: f32, r: f32) -> bool {
    let (lo, hi) = (at + r, at + side - r);
    let (dx, dy) = (x - x.clamp(lo, hi), y - y.clamp(lo, hi));
    x >= at && x <= at + side && y >= at && y <= at + side && dx * dx + dy * dy <= r * r
}

fn pixels(color: Color, keep: impl Fn(f32, f32) -> bool) -> Vec<Cmd> {
    let n = MARK_SIZE as usize;
    let mut cmds = Vec::new();
    for row in 0..n {
        let y = row as f32 + 0.5;
        let mut run: Option<usize> = None;
        for col in 0..=n {
            let on = col < n && keep(col as f32 + 0.5, y);
            match (on, run) {
                (true, None) => run = Some(col),
                (false, Some(from)) => {
                    cmds.push(Cmd::Fill { rect: Rect::new(from as f32, row as f32, (col - from) as f32, 1.0), color });
                    run = None;
                }
                _ => {}
            }
        }
    }
    cmds
}

fn outline(r: f32, color: Color) -> Vec<Cmd> {
    let inner = (r - FRAME).max(0.0);
    pixels(color, |x, y| inside(x, y, 0.0, MARK_SIZE, r) && !inside(x, y, FRAME, MARK_SIZE - 2.0 * FRAME, inner))
}

impl Ui {
    pub fn selector_mark(&mut self, kind: Selector, selected: bool, opts: MarkOpts) {
        let t = *self.theme();
        let line = if selected || opts.lit {
            t.text
        } else if opts.on_selection {
            t.muted
        } else {
            t.edge
        };
        let fade = |c| t.disabled_if(c, opts.disabled);
        let (line, inner) = (fade(line), selected.then(|| fade(t.text)));
        let mut cmds = outline(kind.radius(), line);
        if let Some(c) = inner {
            match kind {
                Selector::Multiple => cmds.extend(CHECK.into_iter().map(|(x, y)| Cmd::Fill { rect: Rect::new(x, y, 1.0, 1.0), color: c })),
                Selector::Single => {
                    let at = (MARK_SIZE - DOT) / 2.0;
                    cmds.extend(pixels(c, |x, y| inside(x, y, at, DOT, DOT / 2.0)));
                }
            }
        }
        let style = Style { w: Dim::Px(MARK_SIZE), h: Dim::Px(MARK_SIZE), shrink: 0.0, ..Style::default() };
        self.add("mark", style, Paint::Cmds(cmds));
    }

    pub fn selector(&mut self, key: &str, label: &str, kind: Selector, selected: bool, opts: SelectorOpts) -> Resp {
        let id = self.key(key);
        let resp = self.interact(id, opts.disabled, Cursor::Hand);
        if resp.clicked {
            self.redraw = true;
        }
        let t = *self.theme();
        let style = Style { h: Dim::Px(CONTROL_COMPACT), gap: Vec2::new(GAP, 0.0), align_items: Align::Center, justify_self: Some(Align::Start), ..Style::default() };
        self.open(key, id, style, Paint::None);
        self.selector_mark(kind, selected, MarkOpts { disabled: opts.disabled, lit: resp.hovered || resp.held, on_selection: false });
        if !label.is_empty() {
            let word = t.disabled_if(t.text, opts.disabled);
            self.add_text(label, TextLook::body(Tone::Text), word, false, Style::default());
        }
        self.close();
        resp
    }
}
