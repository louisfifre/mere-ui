//! An editor for a list of points joined by straight segments: a fan's curve, a graphic equaliser. The points stay
//! sorted by x, each one held strictly between its neighbours, as the thumbs of a multi-thumb slider are (WAI-ARIA
//! APG), so the order never breaks under the pointer. The two end points are kept: they move only up and down, and
//! cannot be removed, so the curve always covers the same span of x. Each axis has its `NumberSpec` and every value
//! set goes through `slider_value`, so what is stored is always a value the spec allows.
//!
//! The kit keeps no per-widget state, so the point the pointer holds and the one the keys act on live in a
//! `PointListEdit` the caller owns, as `CurveEdit` does. Typing the selected point's numbers is left to the
//! application (two number fields beside the canvas, as fan tools do): the editor only says which one is selected.
//!
//! Drawn for the pixel style: the segments are a crisp polyline through whole pixels, the points squares on whole
//! pixels that grow one step under the pointer and when selected (a sign of where the keys act, not a weight).

use mere_app::Key;
use mere_draw::{Cmd, DrawList};
use mere_layout::{Dim, Style};
use mere_math::{Rect, Vec2};

use crate::number::NumberSpec;
use crate::slider::slider_value;
use crate::ui::{Resp, Ui};

use crate::tokens::{FRAME, POINT_GRAB as GRAB, POINT_HALF as HALF, POINT_HALF_LIT as HALF_LIT};

/// The plot is kept this far inside the canvas, so that a grown point at an end stays inside the focus ring.
const PAD: f32 = HALF_LIT + 1.0;
/// Steps an arrow moves with Shift held.
const BIG: f64 = 10.0;

/// What the editor remembers between frames.
#[derive(Copy, Clone, Debug, Default)]
pub struct PointListEdit {
    /// The point the pointer holds, from a press on it until the button is up.
    pub drag: Option<usize>,
    /// Where the press fell, and how far from the held point's pixel: the point follows the pointer's moves from
    /// there, so that a press beside a point, or on it without a move, selects it without shifting it.
    pub from: Vec2,
    pub grab: Vec2,
    /// The point the keys act on; the application shows its numbers.
    pub selected: usize,
}

/// The two axes of the plot, and the canvas's size they are drawn in.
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
    /// The pixel whose square holds the point, in the canvas's own coordinates (y up in values, down on screen).
    fn cell(&self, p: [f64; 2]) -> Vec2 {
        let (sw, sh) = ((self.w - 1.0 - 2.0 * PAD).max(0.0), (self.h - 1.0 - 2.0 * PAD).max(0.0));
        Vec2::new(PAD + (share(self.x, p[0]) as f32 * sw).round(), PAD + ((1.0 - share(self.y, p[1])) as f32 * sh).round())
    }

    /// The values under a spot of the canvas, each snapped to its axis's step.
    fn value(&self, at: Vec2) -> [f64; 2] {
        let (sw, sh) = ((self.w - 1.0 - 2.0 * PAD).max(1.0), (self.h - 1.0 - 2.0 * PAD).max(1.0));
        [slider_value(self.x, ((at.x - PAD) / sw) as f64), slider_value(self.y, (1.0 - (at.y - PAD) / sh) as f64)]
    }

    /// The point within `GRAB` of `at`, the nearest when several are.
    fn nearest(&self, points: &[[f64; 2]], at: Vec2) -> Option<usize> {
        let d = |p: [f64; 2]| {
            let c = self.cell(p);
            (c.x + 0.5 - at.x).abs().max((c.y + 0.5 - at.y).abs())
        };
        let i = (0..points.len()).min_by(|&a, &b| d(points[a]).total_cmp(&d(points[b])))?;
        (d(points[i]) <= GRAB).then_some(i)
    }
}

/// Sets point `i` to `to` as far as the rules allow: each value snapped to its spec, x held a step inside its
/// neighbours' (an end point's x not moved at all).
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

/// Puts a point at `at` (values already snapped) where it falls in x, unless a point already has that x or it lies
/// outside the ends. Answers its index.
fn insert(points: &mut Vec<[f64; 2]>, at: [f64; 2]) -> Option<usize> {
    let i = points.iter().position(|p| p[0] >= at[0])?;
    if i == 0 || points[i][0] == at[0] {
        return None;
    }
    points.insert(i, at);
    Some(i)
}

/// Removes point `i` unless it is an end. The selection stays on the same point, or goes to the one before the
/// removed one; a drag ends.
fn remove(points: &mut Vec<[f64; 2]>, i: usize, state: &mut PointListEdit) {
    if i != 0 && i + 1 < points.len() {
        points.remove(i);
        state.drag = None;
        if state.selected >= i {
            state.selected -= 1;
        }
    }
}

/// A canvas of `size` px editing `points`, sorted by x with at least two (the ends), x along `x` and y up along `y`.
/// Pointer: drag a point to move it; double-click the background to add one; double-click a point or right-click it
/// to remove it. Keys, once focused: Ctrl+Left and Ctrl+Right select the neighbour point, Home and End the first and
/// the last, the arrows move the selected one a step (ten with Shift), Enter adds one halfway along the segment after
/// it, Delete removes it. Compare `points` before and after to know whether they changed.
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
            // Exactly two: the backend counts a triple press as 3, and its third press must not undo the second's.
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
                        // The held point moved one place on if the new one went in before it.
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
