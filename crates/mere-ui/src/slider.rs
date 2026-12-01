//! A horizontal slider over a `NumberSpec`: the same min, max and step a number field has, so a setting can be
//! typed or dragged and mean the same values. It is a focusable canvas, so Tab reaches it and its keys are not
//! read by another widget. The value is only ever set from the pointer's share of the track or from a step, both
//! through `slider_value`, so what is shown is always a value the spec allows.

use mere_app::Key;
use mere_draw::Cmd;
use mere_layout::{Dim, Style};
use mere_math::{Rect, Vec2};

use crate::number::NumberSpec;
use crate::tokens::CONTROL_COMPACT;
use crate::ui::{Resp, Ui};

/// The thumb's radius. No token has this size: the toggle's knob is a different control.
const THUMB_R: f32 = 6.0;

/// Digits after the decimal point of `x` as it is written, at most 10 (number.rs keeps its own, private).
fn decimals(x: f64) -> usize {
    format!("{x}").split_once('.').map_or(0, |(_, d)| d.len()).min(10)
}

/// The value at `share` (0 to 1) of the way from min to max: snapped to the nearest multiple of `step` counted
/// from min, clamped, and rounded to the digits step and min have so that 0.1 + 3 x 0.1 prints 0.4.
pub fn slider_value(spec: NumberSpec, share: f64) -> f64 {
    let share = if share.is_finite() { share.clamp(0.0, 1.0) } else { 0.0 };
    let raw = spec.min + share * (spec.max - spec.min);
    let v = if spec.step > 0.0 { spec.min + ((raw - spec.min) / spec.step).round() * spec.step } else { raw };
    let v = v.clamp(spec.min, spec.max);
    let scale = 10f64.powi(decimals(spec.step).max(decimals(spec.min)) as i32);
    ((v * scale).round() / scale).clamp(spec.min, spec.max)
}

/// The share of the range a value is at.
fn share_of(spec: NumberSpec, v: f64) -> f64 {
    if spec.max > spec.min { ((v - spec.min) / (spec.max - spec.min)).clamp(0.0, 1.0) } else { 0.0 }
}

/// A slider `width` px wide and `CONTROL_COMPACT` tall (the compact controls' height). A press or a drag sets
/// `value`; Left and Down lower it a step, Right and Up raise it, Home gives min and End gives max. The answer
/// says what the pointer did; compare `value` before and after to know whether it changed.
pub fn slider(ui: &mut Ui, key: &str, value: &mut f64, spec: NumberSpec, width: f32) -> Resp {
    let style = Style { w: Dim::Px(width), h: Dim::Px(CONTROL_COMPACT), shrink: 0.0, ..Style::default() };
    let (line, text) = (ui.theme().line, ui.theme().text);
    ui.canvas_focus(key, style, false, |ui, resp, keys| {
        // The thumb stays inside the width, so the track the pointer maps onto is the width less its radius twice.
        let span = (width - 2.0 * THUMB_R).max(1.0);
        if resp.held {
            if let (Some(p), Some(r)) = (ui.pointer(), resp.rect) {
                *value = slider_value(spec, ((p.x - r.x - THUMB_R) / span) as f64);
            }
        }
        for (k, _) in &keys.keys {
            let step = |dir: f64| slider_value(spec, share_of(spec, *value + dir * spec.step));
            match k {
                Key::Left | Key::Down => *value = step(-1.0),
                Key::Right | Key::Up => *value = step(1.0),
                Key::Home => *value = spec.min,
                Key::End => *value = spec.max,
                _ => {}
            }
        }
        let mid = (CONTROL_COMPACT / 2.0).floor();
        let x = THUMB_R + share_of(spec, *value) as f32 * span;
        let mut cmds = vec![
            Cmd::Fill { rect: Rect::new(0.0, mid, width, 1.0), color: line },
            Cmd::Fill { rect: Rect::new(0.0, mid, x, 1.0), color: text },
            Cmd::Disc { center: Vec2::new(x, mid + 0.5), radius: THUMB_R, color: text },
        ];
        if keys.focused {
            cmds.push(ui.focus_ring(Rect::new(0.0, 0.0, width, CONTROL_COMPACT)));
        }
        cmds
    })
}
