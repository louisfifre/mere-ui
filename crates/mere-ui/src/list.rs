
use mere_app::Cursor;
use mere_draw::Cmd;
use mere_math::{Color, Vec2};
use mere_layout::{Align, Dim, Display, Edges, Justify, Style, Track, Tracks};

use crate::id::Id;
use crate::text::{TextLook, Tone};
use crate::theme::mix;
use crate::tokens::{FADE_DIM, FADE_LIT, GAP, GAP_WIDE, INSET_HAIR, INSET_TIGHT, LIST_HEAD_SHARE_MIN, LIST_HEAD_WIDTH_MIN, LIST_SHARE_MIN, LIST_WIDTH_MIN, TREND_PLOT_H};
use crate::ui::{Paint, Resp, Ui};

pub struct ListRow<'a> {
    pub swatch: Color,
    pub name: &'a str,
    pub width: &'a str,
    pub share: &'a str,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct RowOpts {
    pub pressed: bool,
    pub choosing: bool,
    pub absent: bool,
    pub mark: bool,
}

#[derive(Copy, Clone, Debug, Default)]
pub struct PartOpts {
    pub pressed: bool,
    pub first: bool,
    pub action: bool,
}

pub const SWATCH_W: f32 = crate::tokens::SWATCH;
pub const ROW_GAP: f32 = crate::tokens::GAP;
pub const WIDTH_MIN: f32 = LIST_WIDTH_MIN;
pub const SHARE_MIN: f32 = LIST_SHARE_MIN;
pub const PLOT_H: f32 = TREND_PLOT_H;

fn cols() -> Tracks {
    Tracks::new(&[Track::Px(SWATCH_W), Track::MinMaxFr0(1.0), Track::Auto, Track::Auto])
}

fn grid(pad: Edges) -> Style {
    Style { display: Display::Grid, cols: cols(), gap: Vec2::new(ROW_GAP, 0.0), align_items: Align::Center, pad, ..Style::default() }
}

fn end_cell(min_w: f32) -> Style {
    Style { min_w: Dim::Px(min_w), justify: Justify::End, ..Style::default() }
}

impl Ui {
    pub fn list_row(&mut self, key: &str, row: &ListRow, opts: RowOpts) -> Resp {
        let id = self.key(key);
        let mut resp = self.interact(id, false, if opts.absent { Cursor::Arrow } else { Cursor::Hand });
        if opts.absent {
            resp.clicked = false;
        }
        let t = *self.theme();
        let o = if opts.choosing && !opts.pressed {
            if resp.hovered { FADE_LIT } else { FADE_DIM }
        } else {
            1.0
        };
        let swatch_o = o * if opts.absent { FADE_DIM } else { 1.0 };
        let body = TextLook::body(Tone::Text);
        let name_color = t.faded(if opts.absent { t.muted } else { t.text }, o);

        self.open(key, id, grid(Edges::vh(INSET_TIGHT, 0.0)), Paint::None);
        let fill = t.faded(row.swatch, swatch_o);
        let frame = t.faded(mix(Color::hex(0x808080), 0.35, row.swatch), swatch_o);
        let swatch = Style { w: Dim::Px(SWATCH_W), h: Dim::Px(SWATCH_W), ..Style::default() };
        if opts.mark {
            let shadow = Color::rgb8(0, 0, 0).with_alpha(0.55 * swatch_o);
            let cmds = vec![
                Cmd::Disc { center: Vec2::new(6.0, 6.0), radius: 5.0, color: fill },
                Cmd::Ring { center: Vec2::new(6.0, 6.0), radius: 5.5, width: 1.0, color: shadow },
            ];
            self.add("swatch", swatch, Paint::Cmds(cmds));
        } else {
            self.add("swatch", swatch, Paint::Box { fill: Some(fill), frame: Some(frame) });
        }
        self.add_ellipsis(row.name, body, name_color, resp.hovered && !opts.absent);
        if !opts.absent {
            self.cell("width", end_cell(WIDTH_MIN), row.width, body, t.faded(t.muted, o));
            self.cell("share", end_cell(SHARE_MIN), row.share, body, t.faded(t.text, o));
        }
        self.close();
        resp
    }

    pub fn list_part(&mut self, key: &str, name: &str, share: &str, opts: PartOpts) -> Resp {
        let id = self.key(key);
        let mut resp = self.interact(id, !opts.action, Cursor::Hand);
        if !opts.action {
            resp.clicked = false;
        }
        let t = *self.theme();
        let look = TextLook::small(Tone::Text);
        let color = if opts.pressed { t.text } else { t.muted };
        let style = Style {
            align_items: Align::Baseline,
            pad: Edges::new(if opts.first { INSET_HAIR } else { GAP_WIDE }, 0.0, INSET_TIGHT, 0.0),
            ..grid(Edges::default())
        };
        self.open(key, id, style, Paint::None);
        self.add("pad", Style { w: Dim::Px(SWATCH_W), ..Style::default() }, Paint::None);
        self.add_ellipsis(name, look, color, opts.action && resp.hovered);
        self.add("gap", Style::default(), Paint::None);
        self.cell("share", end_cell(LIST_HEAD_SHARE_MIN), share, look, color);
        self.close();
        resp
    }

    pub fn list_head(&mut self, key: &str, column: &str, width: &str, share: &str) -> [Id; 2] {
        let id = self.key(key);
        let t = *self.theme();
        let look = TextLook::small(Tone::Muted);
        self.open(key, id, grid(Edges::default()), Paint::None);
        self.add("pad", Style { w: Dim::Px(SWATCH_W), ..Style::default() }, Paint::None);
        self.add_text(column, look, t.muted, false, Style::default());
        let w = self.cell("width", end_cell(LIST_HEAD_WIDTH_MIN), width, look, t.muted);
        let s = self.cell("share", end_cell(LIST_HEAD_SHARE_MIN), share, look, t.muted);
        self.close();
        [w, s]
    }

    pub fn trend_row(&mut self, key: &str, name: &str, value: &str, plot: Vec<Cmd>) -> Id {
        let id = self.key(key);
        let t = *self.theme();
        let style = Style {
            display: Display::Grid,
            cols: Tracks::new(&[Track::MinMaxFr0(1.0), Track::Auto]),
            gap: Vec2::new(GAP, 0.0),
            align_items: Align::Baseline,
            ..Style::default()
        };
        self.open(key, id, style, Paint::None);
        let body = TextLook::body(Tone::Text);
        self.add_ellipsis(name, body, t.text, false);
        self.add_text(value, body, t.text, false, Style::default());
        let slot = self.key("plot");
        self.open("plot", slot, Style { col_span_all: true, h: Dim::Px(PLOT_H), ..Style::default() }, Paint::Cmds(plot));
        self.close();
        self.close();
        slot
    }

    fn cell(&mut self, name: &str, style: Style, text: &str, look: TextLook, color: Color) -> Id {
        let id = self.key(name);
        self.open(name, id, style, Paint::None);
        self.add_text(text, look, color, false, Style::default());
        self.close();
        id
    }
}
