
use mere_app::Key;
use mere_draw::{Cmd, DrawList};
use mere_layout::{Dim, Style};
use mere_math::{Rect, Vec2};

use crate::number::NumberSpec;
use crate::slider::slider_value;
use crate::ui::{Resp, Ui};

use crate::tokens::{FRAME, POINT_GRAB as GRAB, POINT_HALF as HALF, POINT_HALF_LIT as HALF_LIT};

const PAD: f32 = HALF_LIT + 1.0;
const BIG: f64 = 10.0;

#[derive(Copy, Clone, Debug, Default)]
pub struct PointListEdit {
    pub drag: Option<usize>,
    pub from: Vec2,
    pub grab: Vec2,
    pub selected: usize,
}

struct Plot {
    x: NumberSpec,
    y: NumberSpec,
    w: f32,
    h: f32,
}

fn share(spec: NumberSpec, v: f64) -> f64 {
    if spec.max > spec.min { (v - spec.min) / (spec.max - spec.min) } else { 0.0 }
}

impl Plot {
    fn cell(&self, p: [f64; 2]) -> Vec2 {
        let (sw, sh) = ((self.w - 1.0 - 2.0 * PAD).max(0.0), (self.h - 1.0 - 2.0 * PAD).max(0.0));
        Vec2::new(PAD + (share(self.x, p[0]) as f32 * sw).round(), PAD + ((1.0 - share(self.y, p[1])) as f32 * sh).round())
    }

    fn value(&self, at: Vec2) -> [f64; 2] {
        let (sw, sh) = ((self.w - 1.0 - 2.0 * PAD).max(1.0), (self.h - 1.0 - 2.0 * PAD).max(1.0));
        [slider_value(self.x, ((at.x - PAD) / sw) as f64), slider_value(self.y, (1.0 - (at.y - PAD) / sh) as f64)]
    }

    fn nearest(&self, points: &[[f64; 2]], at: Vec2) -> Option<usize> {
        let d = |p: [f64; 2]| {
            let c = self.cell(p);
            (c.x + 0.5 - at.x).abs().max((c.y + 0.5 - at.y).abs())
        };
        let i = (0..points.len()).min_by(|&a, &b| d(points[a]).total_cmp(&d(points[b])))?;
        (d(points[i]) <= GRAB).then_some(i)
    }
}

fn put(points: &mut [[f64; 2]], i: usize, to: [f64; 2], plot: &Plot) {
    let snap = |spec: NumberSpec, v: f64| slider_value(spec, share(spec, v));
    let last = points.len() - 1;
    if i != 0 && i != last {
        let (lo, hi) = (points[i - 1][0] + plot.x.step, points[i + 1][0] - plot.x.step);
        if lo <= hi {
            points[i][0] = snap(plot.x, to[0]).clamp(lo, hi);
        }
    }
    points[i][1] = snap(plot.y, to[1]);
}

fn insert(points: &mut Vec<[f64; 2]>, at: [f64; 2]) -> Option<usize> {
    let i = points.iter().position(|p| p[0] >= at[0])?;
    if i == 0 || points[i][0] == at[0] {
        return None;
    }
    points.insert(i, at);
    Some(i)
}

fn remove(points: &mut Vec<[f64; 2]>, i: usize, state: &mut PointListEdit) {
    if i != 0 && i + 1 < points.len() {
        points.remove(i);
        state.drag = None;
        if state.selected >= i {
            state.selected -= 1;
        }
    }
}

pub fn point_list_edit(ui: &mut Ui, key: &str, points: &mut Vec<[f64; 2]>, x: NumberSpec, y: NumberSpec, size: Vec2, state: &mut PointListEdit) -> Resp {
    let (w, h) = (size.x, size.y);
    let style = Style { w: Dim::Px(w), h: Dim::Px(h), shrink: 0.0, ..Style::default() };
    let (line, muted, text) = (ui.theme().line, ui.theme().muted, ui.theme().text);
    let plot = Plot { x, y, w, h };
    ui.canvas_focus(key, style, false, |ui, resp, keys| {
        let origin = resp.rect.map(|r| Vec2::new(r.x, r.y));
        let local = |p: Vec2| origin.map(|o| Vec2::new(p.x - o.x, p.y - o.y));
        let pointer = ui.pointer().and_then(local);
        if points.len() < 2 {
            return Vec::new();
        }
        if resp.pressed {
            let near = pointer.and_then(|p| plot.nearest(points, p));
            state.drag = None;
            match (near, ui.clicks() == 2, pointer) {
                (Some(i), true, _) => remove(points, i, state),
                (Some(i), false, Some(p)) => {
                    let c = plot.cell(points[i]);
                    state.from = p;
                    state.grab = Vec2::new(p.x - c.x, p.y - c.y);
                    state.drag = Some(i);
                    state.selected = i;
                }
                (None, true, Some(p)) => {
                    if let Some(i) = insert(points, plot.value(p)) {
                        state.selected = i;
                    }
                }
                _ => {}
            }
        }
        if let Some(i) = ui.right_pressed(resp.id).and_then(local).and_then(|p| plot.nearest(points, p)) {
            remove(points, i, state);
        }
        if !resp.held {
            state.drag = None;
        }
        if let (Some(i), Some(p)) = (state.drag, pointer.filter(|&p| p != state.from)) {
            put(points, i, plot.value(Vec2::new(p.x - state.grab.x, p.y - state.grab.y)), &plot);
        }
        state.selected = state.selected.min(points.len() - 1);
        for &(k, m) in &keys.keys {
            let i = state.selected;
            let n = if m.shift { BIG } else { 1.0 };
            let nudge = |points: &mut Vec<[f64; 2]>, dx: f64, dy: f64| {
                let p = points[i];
                put(points, i, [p[0] + dx * x.step, p[1] + dy * y.step], &plot);
            };
            match k {
                Key::Left if m.ctrl => state.selected = i.saturating_sub(1),
                Key::Right if m.ctrl => state.selected = (i + 1).min(points.len() - 1),
                Key::Home => state.selected = 0,
                Key::End => state.selected = points.len() - 1,
                Key::Left => nudge(points, -n, 0.0),
                Key::Right => nudge(points, n, 0.0),
                Key::Up => nudge(points, 0.0, n),
                Key::Down => nudge(points, 0.0, -n),
                Key::Enter => {
                    let j = if i + 1 < points.len() { i } else { i - 1 };
                    let (a, b) = (points[j], points[j + 1]);
                    let mid = [slider_value(x, share(x, (a[0] + b[0]) / 2.0)), slider_value(y, share(y, (a[1] + b[1]) / 2.0))];
                    if let Some(at) = insert(points, mid) {
                        state.selected = at;
                        if let Some(d) = state.drag.filter(|&d| d >= at) {
                            state.drag = Some(d + 1);
                        }
                    }
                }
                Key::Delete => remove(points, i, state),
                _ => {}
            }
        }

        let lit = state.drag.or_else(|| if resp.hovered { pointer.and_then(|p| plot.nearest(points, p)) } else { None });
        let mut list = DrawList { cmds: vec![Cmd::Frame { rect: Rect::new(0.0, 0.0, w, h), width_px: FRAME, color: line }] };
        let cells: Vec<Vec2> = points.iter().map(|&p| plot.cell(p)).collect();
        list.crisp_polyline(&cells.iter().map(|c| Vec2::new(c.x + 0.5, c.y + 0.5)).collect::<Vec<_>>(), text);
        for (i, c) in cells.iter().enumerate() {
            let grown = lit == Some(i) || state.selected == i;
            let half = if grown { HALF_LIT } else { HALF };
            let color = if grown { text } else { muted };
            list.fill(Rect::new(c.x - half, c.y - half, 2.0 * half + 1.0, 2.0 * half + 1.0), color);
        }
        if keys.focused {
            list.cmds.push(ui.focus_ring(Rect::new(0.0, 0.0, w, h)));
        }
        list.cmds
    })
}
