
use mere_log::observe;
use mere_math::{Color, Rect, Vec2};
use mere_layout::{Dim, Edges, Margin, Overflow, Side, Style};

use crate::id::Id;
use crate::ui::{Paint, Ui};

pub const GUTTER: f32 = crate::tokens::SPACE_12;
pub const THUMB_MIN: f32 = crate::tokens::SCROLL_THUMB_MIN;
pub const WHEEL_STEP: f32 = 100.0;
pub const ARROW: f32 = crate::tokens::SPACE_12;
pub const THUMB_W: f32 = crate::tokens::SCROLL_THUMB_W;
const THUMB_X: f32 = ((GUTTER - THUMB_W) / 2.0).ceil();
const TRACK_X: f32 = THUMB_X + (THUMB_W - crate::tokens::FRAME) / 2.0;

#[derive(Copy, Clone, Debug, Default)]
pub struct ScrollOpts {
    pub fade: f32,
}

impl ScrollOpts {
    pub const LIST: ScrollOpts = ScrollOpts { fade: 28.0 };
}

#[derive(Copy, Clone, Debug)]
pub struct ScrollResp {
    pub id: Id,
    pub max: f32,
    pub overflow: bool,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum BarHot {
    None,
    Thumb,
    Up,
    Down,
}

#[derive(Copy, Clone, Debug)]
pub(crate) struct ScrollPaint {
    pub id: Id,
    pub y: f32,
    pub fade: f32,
    pub gutter: bool,
    pub line: Color,
    pub muted: Color,
    pub text: Color,
    pub hot: BarHot,
    pub ground: Color,
}

#[derive(Copy, Clone, Debug)]
pub(crate) struct ScrollMetrics {
    pub visible: Rect,
    pub view: Rect,
    pub content_h: f32,
    pub max: f32,
    pub off: f32,
    pub overflow: bool,
    pub gutter: bool,
}

fn gutter_x(view: Rect) -> f32 {
    view.x + view.w - GUTTER
}

pub(crate) fn track_rect(view: Rect) -> Rect {
    Rect::new(gutter_x(view) + TRACK_X, view.y + ARROW, 1.0, (view.h - 2.0 * ARROW).max(0.0))
}

pub(crate) fn thumb_rect(view: Rect, content_h: f32, max: f32, off: f32) -> Rect {
    let track = track_rect(view);
    let h = (track.h * view.h / content_h).max(THUMB_MIN).min(track.h);
    let y = if max > 0.0 { track.y + (track.h - h) * off / max } else { track.y };
    Rect::new(gutter_x(view) + THUMB_X, y, THUMB_W, h)
}

pub(crate) fn thumb_grip(view: Rect, thumb: Rect) -> Rect {
    Rect::new(view.x + view.w - GUTTER, thumb.y, GUTTER, thumb.h)
}

pub(crate) fn arrow_rects(view: Rect) -> (Rect, Rect) {
    let x = view.x + view.w - GUTTER;
    (Rect::new(x, view.y, GUTTER, ARROW), Rect::new(x, view.y + view.h - ARROW, GUTTER, ARROW))
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum ArrowDir {
    Up,
    Down,
}

pub(crate) fn chevron(area: Rect, dir: ArrowDir) -> Vec<Vec2> {
    let (cx, cy) = (area.x + area.w / 2.0, area.y + area.h / 2.0);
    let (tip, foot) = match dir {
        ArrowDir::Up => (cy - 1.5, cy + 1.5),
        ArrowDir::Down => (cy + 1.5, cy - 1.5),
    };
    vec![Vec2::new(cx - 2.5, foot), Vec2::new(cx, tip), Vec2::new(cx + 2.5, foot)]
}

pub fn arrows_shown(max: f32, off: f32) -> (bool, bool) {
    (off > 0.5, off < max - 0.5)
}

pub fn scroll_style() -> Style {
    Style {
        column: true,
        grow: 1.0,
        shrink: 1.0,
        basis: Dim::Px(0.0),
        min_h: Dim::Px(0.0),
        margin: Margin { right: Side::Px(-GUTTER), ..Margin::default() },
        pad: Edges::new(0.0, GUTTER, crate::tokens::SECTION, 0.0),
        overflow: Overflow::ScrollY,
        ..Style::default()
    }
}

impl Ui {
    pub fn scroll(&mut self, key: &str, y: &mut f32, style: Style, opts: ScrollOpts, body: impl FnOnce(&mut Ui)) -> ScrollResp {
        let id = self.key(key);
        let m = self.scrolls.get(&id).copied();
        let gutter = m.is_some_and(|m| m.overflow);
        let mut style = Style { overflow: Overflow::ScrollY, ..style };
        if gutter {
            style.pad.right += GUTTER;
        }
        let node = self.open(key, id, style, Paint::None);
        body(self);

        let thumb_id = self.key("thumb");
        let mut hot = BarHot::None;
        if let Some(m) = m {
            let thumb = thumb_rect(m.view, m.content_h, m.max, m.off);
            let grip = thumb_grip(m.view, thumb);
            let (up, down) = arrow_rects(m.view);
            let (show_up, show_down) = arrows_shown(m.max, m.off);
            if m.overflow && self.input.pressed && self.active.is_none() {
                if let Some(p) = self.input.press_pos {
                    if grip.contains(p) {
                        self.active = Some(thumb_id);
                        self.grab = Some(p.y - thumb.y);
                    } else if show_up && up.contains(p) {
                        *y -= WHEEL_STEP;
                    } else if show_down && down.contains(p) {
                        *y += WHEEL_STEP;
                    }
                }
            }
            if self.active == Some(thumb_id) && self.input.down {
                let track = track_rect(m.view);
                let room = track.h - thumb.h;
                if let (Some(p), Some(grab)) = (self.input.pos, self.grab) {
                    if room > 0.0 {
                        *y = (p.y - grab - track.y) / room * m.max;
                    }
                }
            }
            if m.overflow {
                hot = if self.active == Some(thumb_id) {
                    BarHot::Thumb
                } else {
                    match self.input.pos {
                        Some(p) if self.active.is_none() && grip.contains(p) => BarHot::Thumb,
                        Some(p) if self.active.is_none() && show_up && up.contains(p) => BarHot::Up,
                        Some(p) if self.active.is_none() && show_down && down.contains(p) => BarHot::Down,
                        _ => BarHot::None,
                    }
                };
            }
            if self.input.wheel != 0.0 && m.max > 0.0 && self.input.wheel_pos.is_some_and(|p| m.visible.contains(p)) {
                *y -= self.input.wheel * WHEEL_STEP;
                self.input.wheel = 0.0;
                observe!(Debug, "scroll {:x} to {}", id.0, *y);
            }
            *y = y.clamp(0.0, m.max);
        } else {
            *y = y.max(0.0);
        }

        let t = *self.theme();
        self.set_paint(node, Paint::Scroll(ScrollPaint { id, y: *y, fade: opts.fade, gutter, line: t.line, muted: t.muted, text: t.text, hot, ground: t.ground }));
        self.close();
        ScrollResp { id, max: m.map_or(0.0, |m| m.max), overflow: m.is_some_and(|m| m.overflow) }
    }
}
