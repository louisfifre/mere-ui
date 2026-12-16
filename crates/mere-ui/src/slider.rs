
use mere_app::Key;
use mere_draw::Cmd;
use mere_layout::{Dim, Style};
use mere_math::{Rect, Vec2};

use crate::number::NumberSpec;
use crate::tokens::CONTROL_COMPACT;
use crate::ui::{Resp, Ui};

const THUMB_R: f32 = crate::tokens::SLIDER_THUMB_R;

fn decimals(x: f64) -> usize {
    format!("{x}").split_once('.').map_or(0, |(_, d)| d.len()).min(10)
}

pub fn slider_value(spec: NumberSpec, share: f64) -> f64 {
    let share = if share.is_finite() { share.clamp(0.0, 1.0) } else { 0.0 };
    let raw = spec.min + share * (spec.max - spec.min);
    let v = if spec.step > 0.0 { spec.min + ((raw - spec.min) / spec.step).round() * spec.step } else { raw };
    let v = v.clamp(spec.min, spec.max);
    let scale = 10f64.powi(decimals(spec.step).max(decimals(spec.min)) as i32);
    ((v * scale).round() / scale).clamp(spec.min, spec.max)
}

fn share_of(spec: NumberSpec, v: f64) -> f64 {
    if spec.max > spec.min { ((v - spec.min) / (spec.max - spec.min)).clamp(0.0, 1.0) } else { 0.0 }
}

pub fn slider(ui: &mut Ui, key: &str, value: &mut f64, spec: NumberSpec, width: f32) -> Resp {
    let style = Style { w: Dim::Px(width), h: Dim::Px(CONTROL_COMPACT), shrink: 0.0, ..Style::default() };
    let (line, text) = (ui.theme().line, ui.theme().text);
    ui.canvas_focus(key, style, false, |ui, resp, keys| {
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
