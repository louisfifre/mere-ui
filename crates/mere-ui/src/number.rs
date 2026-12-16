
use mere_layout::Dim;

use crate::edit::Edit;
use crate::field::{Extra, FieldResp, Shape, Target};
use crate::ui::Ui;

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct NumberSpec {
    pub min: f64,
    pub max: f64,
    pub step: f64,
}

impl NumberSpec {
    pub const ANY: NumberSpec = NumberSpec { min: f64::NEG_INFINITY, max: f64::INFINITY, step: 1.0 };
}

#[derive(Copy, Clone, Debug)]
pub struct NumberOpts {
    pub width: Dim,
    pub right: bool,
    pub pad_v: f32,
    pub disabled: bool,
}

impl Default for NumberOpts {
    fn default() -> Self {
        NumberOpts { width: Dim::Auto, right: true, pad_v: 3.0, disabled: false }
    }
}

pub(crate) fn js_number(v: f64) -> String {
    let v = if v == 0.0 { 0.0 } else { v };
    format!("{v}")
}

pub(crate) fn live(buffer: &str, v: &mut f64) -> bool {
    match buffer.trim().parse::<f64>() {
        Ok(p) if p.is_finite() && p != *v => {
            *v = p;
            true
        }
        _ => false,
    }
}

pub(crate) fn commit(buffer: &str, v: &mut f64, spec: NumberSpec, at_focus: f64) -> bool {
    let next = match buffer.trim().parse::<f64>() {
        Ok(p) if p.is_finite() => p.clamp(spec.min, spec.max),
        _ => at_focus,
    };
    let changed = next != *v;
    *v = next;
    changed
}

fn decimals(x: f64) -> usize {
    format!("{x}").split_once('.').map_or(0, |(_, d)| d.len()).min(10)
}

pub(crate) fn step(v: &mut f64, spec: NumberSpec, up: bool, edit: &mut Edit) -> bool {
    let base = if spec.min.is_finite() { spec.min } else { 0.0 };
    let q = (*v - base) / spec.step;
    let n = if up { (q + 1e-9).floor() + 1.0 } else { (q - 1e-9).ceil() - 1.0 };
    let mut next = (base + n * spec.step).clamp(spec.min, spec.max);
    let d = decimals(spec.step).max(if spec.min.is_finite() { decimals(spec.min) } else { 0 });
    let scale = 10f64.powi(d as i32);
    next = (next * scale).round() / scale;
    let changed = next != *v;
    *v = next;
    *edit = Edit::new(&js_number(next));
    changed
}

impl Ui {
    pub fn number(&mut self, key: &str, v: &mut f64, spec: NumberSpec) -> FieldResp {
        self.number_with(key, v, spec, NumberOpts::default())
    }

    pub fn number_with(&mut self, key: &str, v: &mut f64, spec: NumberSpec, opts: NumberOpts) -> FieldResp {
        let extra = Extra { pad_v: Some(opts.pad_v), right: Some(opts.right), disabled: opts.disabled, ..Extra::new(opts.width) };
        self.field(key, Target::Number { v, spec }, Shape::Number, "", extra)
    }
}
