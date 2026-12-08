//! An editor for a cubic Bezier easing curve from (0,0) to (1,1), given by its two inner control points
//! `[x1, y1, x2, y2]`. The kit keeps no per-widget state (one focus, one grab), so the handle being dragged and
//! the one the keys move live in a `CurveEdit` the caller owns. The values are rounded to 0.01 as they are set:
//! that is the resolution a person can mean with a pointer, and it keeps the saved numbers short.

use mere_app::Key;
use mere_draw::Cmd;
use mere_layout::{Dim, Style};
use mere_math::{Rect, Vec2};

use crate::ui::{Resp, Ui};

/// How near a press must be to a handle to take it, in px.
const GRAB: f32 = crate::tokens::CURVE_GRAB;
const HANDLE_R: f32 = crate::tokens::CURVE_HANDLE_R;
const SAMPLES: usize = 48;
const NUDGE: f64 = 0.01;

/// What the editor remembers between frames.
#[derive(Copy, Clone, Debug, Default)]
pub struct CurveEdit {
    /// The handle (0 or 1) the pointer holds, from a press near it until the button is up.
    pub drag: Option<usize>,
    /// The handle the arrow keys move (0 or 1).
    pub selected: usize,
}

/// The point at parameter `t` of the cubic Bezier from (0,0) through (x1,y1), (x2,y2) to (1,1).
pub fn bezier_point(c: &[f64; 4], t: f64) -> (f64, f64) {
    let u = 1.0 - t;
    let (a, b, d) = (3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
    (a * c[0] + b * c[2] + d, a * c[1] + b * c[3] + d)
}

fn round01(v: f64) -> f64 {
    (v.clamp(0.0, 1.0) * 100.0).round() / 100.0
}

/// Where handle `i` is in the canvas's own coordinates (y up in the curve, down on the screen).
fn at(c: &[f64; 4], i: usize, side: f32) -> Vec2 {
    Vec2::new(c[2 * i] as f32 * side, (1.0 - c[2 * i + 1]) as f32 * side)
}

/// The handle within `GRAB` px of `p`, the nearer one when both are.
fn nearest(p: Vec2, c: &[f64; 4], side: f32) -> Option<usize> {
    let d = |i: usize| {
        let h = at(c, i, side);
        ((p.x - h.x).powi(2) + (p.y - h.y).powi(2)).sqrt()
    };
    let i = if d(1) < d(0) { 1 } else { 0 };
    (d(i) <= GRAB).then_some(i)
}

/// A square canvas `side` px wide: x to the right, y up. Drag a handle with the pointer, or press Home or End to
/// pick one and move it 0.01 with the arrows.
pub fn curve_edit(ui: &mut Ui, key: &str, curve: &mut [f64; 4], side: f32, state: &mut CurveEdit) -> Resp {
    let style = Style { w: Dim::Px(side), h: Dim::Px(side), shrink: 0.0, ..Style::default() };
    let (line, muted, text) = (ui.theme().line, ui.theme().muted, ui.theme().text);
    ui.canvas_focus(key, style, false, |ui, resp, keys| {
        let local = match (ui.pointer(), resp.rect) {
            (Some(p), Some(r)) => Some(Vec2::new(p.x - r.x, p.y - r.y)),
            _ => None,
        };
        if resp.pressed {
            state.drag = local.and_then(|p| nearest(p, curve, side));
            if let Some(i) = state.drag {
                state.selected = i;
            }
        }
        if !resp.held {
            state.drag = None;
        }
        if let (Some(i), Some(p)) = (state.drag, local) {
            curve[2 * i] = round01((p.x / side) as f64);
            curve[2 * i + 1] = round01((1.0 - p.y / side) as f64);
        }
        for (k, _) in &keys.keys {
            let i = state.selected;
            match k {
                Key::Home => state.selected = 0,
                Key::End => state.selected = 1,
                Key::Left => curve[2 * i] = round01(curve[2 * i] - NUDGE),
                Key::Right => curve[2 * i] = round01(curve[2 * i] + NUDGE),
                Key::Up => curve[2 * i + 1] = round01(curve[2 * i + 1] + NUDGE),
                Key::Down => curve[2 * i + 1] = round01(curve[2 * i + 1] - NUDGE),
                _ => {}
            }
        }
        let (p1, p2) = (at(curve, 0, side), at(curve, 1, side));
        let lit = state.drag.or_else(|| if resp.hovered { local.and_then(|p| nearest(p, curve, side)) } else { None });
        let points = (0..=SAMPLES)
            .map(|n| {
                let (x, y) = bezier_point(curve, n as f64 / SAMPLES as f64);
                Vec2::new(x as f32 * side, (1.0 - y) as f32 * side)
            })
            .collect();
        let mut cmds = vec![
            Cmd::Frame { rect: Rect::new(0.0, 0.0, side, side), width_px: 1.0, color: line },
            Cmd::Polyline { points: vec![Vec2::new(0.0, side), Vec2::new(side, 0.0)], width: 1.0, color: muted },
            Cmd::Polyline { points: vec![Vec2::new(0.0, side), p1], width: 1.0, color: muted },
            Cmd::Polyline { points: vec![Vec2::new(side, 0.0), p2], width: 1.0, color: muted },
            Cmd::Polyline { points, width: 1.0, color: text },
        ];
        for (i, p) in [p1, p2].into_iter().enumerate() {
            cmds.push(Cmd::Disc { center: p, radius: HANDLE_R, color: if lit == Some(i) { text } else { muted } });
        }
        if keys.focused {
            cmds.push(ui.focus_ring(Rect::new(0.0, 0.0, side, side)));
        }
        cmds
    })
}
