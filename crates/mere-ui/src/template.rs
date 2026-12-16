
use mere_app::Cursor;
use mere_draw::Cmd;
use mere_math::{Rect, Vec2};
use mere_layout::{Dim, Edges, Justify, Margin, Style};

use crate::id::Id;
use crate::scroll::{ScrollOpts, scroll_style};
use crate::tokens::GAP_WIDE;
use crate::ui::{Resp, Ui};

pub const SPLIT_GRIP_W: f32 = crate::tokens::SPACE_8;

#[derive(Copy, Clone, Debug)]
pub struct GripResp {
    pub resp: Resp,
    pub reset: bool,
}

#[derive(Copy, Clone, Debug)]
pub struct StagePlan {
    pub widths: [Option<f32>; 2],
    pub stacked: bool,
    pub stage_h: f32,
    pub gap: f32,
    pub pad: Edges,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Part {
    Side(usize),
    Stage,
}

#[derive(Copy, Clone, Debug)]
pub struct StageResp {
    pub page: Id,
    pub stage: Id,
    pub sides: [Option<Id>; 2],
    pub grips: [Option<GripResp>; 2],
    pub scrolls: [Option<Id>; 2],
}

fn panel_style(w: f32) -> Style {
    Style { column: true, w: Dim::Px(w), shrink: 0.0, min_h: Dim::Px(0.0), ..Style::default() }
}

impl Ui {
    pub fn panel_scroll(&mut self, key: &str, y: &mut f32, body: impl FnOnce(&mut Ui)) -> Id {
        let style = Style { margin: Margin::default(), pad: Edges::new(0.0, 0.0, GAP_WIDE, 0.0), ..scroll_style() };
        self.scroll(key, y, style, ScrollOpts { fade: 0.0 }, body).id
    }

    pub fn split_grip(&mut self, key: &str, gap: f32) -> GripResp {
        let t = *self.theme();
        let style = Style { w: Dim::Px(gap), shrink: 0.0, justify: Justify::Center, ..Style::default() };
        let mut out = None;
        self.node(key, style, |ui| {
            let grip = Style { w: Dim::Px(SPLIT_GRIP_W), shrink: 0.0, ..Style::default() };
            let resp = ui.canvas("grip", grip, |ui, resp| {
                if resp.hovered || resp.held {
                    ui.want_cursor(Cursor::ResizeEW);
                }
                let colour = if resp.held { Some(t.text) } else if resp.hovered { Some(t.muted) } else { None };
                match (colour, resp.rect) {
                    (Some(color), Some(r)) => vec![Cmd::Fill { rect: Rect::new((r.w / 2.0).floor(), 0.0, 1.0, r.h), color }],
                    _ => Vec::new(),
                }
            });
            let reset = resp.pressed && ui.clicks() >= 2;
            out = Some(GripResp { resp, reset });
        });
        out.expect("the grip is built")
    }

    pub fn stage_template(&mut self, key: &str, plan: StagePlan, scroll_y: &mut [f32; 2], mut part: impl FnMut(&mut Ui, Part)) -> StageResp {
        let mut out = StageResp { page: Id::ROOT, stage: Id::ROOT, sides: [None; 2], grips: [None; 2], scrolls: [None; 2] };
        let fills = Style { grow: 1.0, shrink: 1.0, basis: Dim::Px(0.0), min_h: Dim::Px(0.0), w: Dim::Pct(100.0), ..Style::default() };
        if !plan.stacked {
            let page = Style { pad: plan.pad, ..fills };
            let stage = Style { column: true, grow: 1.0, shrink: 1.0, basis: Dim::Px(0.0), min_w: Dim::Px(0.0), min_h: Dim::Px(0.0), ..Style::default() };
            out.page = self.node(key, page, |ui| {
                if let Some(w) = plan.widths[0] {
                    out.sides[0] = Some(ui.node("left", panel_style(w), |ui| part(ui, Part::Side(0))));
                    out.grips[0] = Some(ui.split_grip("gap0", plan.gap));
                }
                out.stage = ui.node("stage", stage, |ui| part(ui, Part::Stage));
                if let Some(w) = plan.widths[1] {
                    out.grips[1] = Some(ui.split_grip("gap1", plan.gap));
                    out.sides[1] = Some(ui.node("right", panel_style(w), |ui| part(ui, Part::Side(1))));
                }
            });
        } else {
            let page = Style { column: true, pad: plan.pad, gap: Vec2::new(0.0, plan.gap), ..fills };
            let stage = Style { column: true, h: Dim::Px(plan.stage_h), shrink: 0.0, min_h: Dim::Px(0.0), ..Style::default() };
            out.page = self.node(key, page, |ui| {
                out.stage = ui.node("stage", stage, |ui| part(ui, Part::Stage));
                let row = Style { gap: Vec2::new(plan.gap, 0.0), ..fills };
                ui.node("panels", row, |ui| {
                    for side in 0..2 {
                        let Some(w) = plan.widths[side] else { continue };
                        let name = if side == 0 { "left" } else { "right" };
                        out.sides[side] = Some(ui.node(name, panel_style(w), |ui| {
                            out.scrolls[side] = Some(ui.panel_scroll("panel", &mut scroll_y[side], |ui| part(ui, Part::Side(side))));
                        }));
                    }
                });
            });
        }
        out
    }
}
