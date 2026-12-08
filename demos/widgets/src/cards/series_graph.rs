//! The series graph card: four sensors over three minutes, one row each (name, value, a crisp one-pixel line), at
//! rest (the last values, no "now" line) and under the pointer (the pointed instant: the "now" line, a mark on
//! each line, the values read there). The Design System has no preview of it yet.
//!
//! The data goes the whole way a real one does: a recorded trace is written as text in LibreHardwareMonitor's
//! `data.json` shape, read by `mere_measure::trace::snapshots`, and each sensor's values are collected by its id.
//! Every value comes from a formula, so the picture is always the same. The second fan has no value for a while, to
//! show the gap; the load is drawn on a fixed 0 to 100 axis.

use std::fmt::Write;

use mere_measure::{Kind, trace};
use mere_ui::tokens::SPACE_256;
use mere_ui::{Series, Theme, Ui, series_graph};

use super::{Block, Card, Cell, State, render};

const SNAPSHOTS: usize = 90;

/// One sensor's value at snapshot `i`, None where it reads no value.
fn temperature(i: usize) -> f64 {
    let t = i as f64 / (SNAPSHOTS - 1) as f64;
    45.0 + 33.0 * (std::f64::consts::PI * t).sin() + 1.5 * (i as f64 * 0.9).sin()
}

fn load(i: usize) -> f64 {
    let t = i as f64;
    let burst = ((t * 0.21).sin() * (t * 0.07).cos()).max(0.0);
    (5.0 + 95.0 * burst.powf(0.7)).clamp(5.0, 100.0)
}

fn fan(i: usize) -> f64 {
    800.0 + (temperature(i) - 45.0).max(0.0) / 33.0 * 1100.0
}

fn gpu_fan(i: usize) -> Option<f64> {
    if (30..45).contains(&i) { None } else { Some(900.0 + 40.0 * load(i).sqrt() * 2.0 + 120.0 * (i as f64 * 0.3).cos()) }
}

fn sensor(out: &mut String, id: usize, name: &str, hardware: &str, kind: &str, kind_id: usize, raw: Option<(f64, &str)>) {
    let raw = match raw {
        Some((v, unit)) => format!("{v:.1} {unit}"),
        None => " RPM".to_string(),
    };
    let _ = write!(
        out,
        r#"{{"id":{id},"Text":"{name}","Min":"","Value":"","Max":"","ImageURL":"","SensorId":"{hardware}/{kind_id}","Type":"{kind}","RawMin":"","RawValue":"{raw}","RawMax":"","Children":[]}}"#
    );
}

/// The trace as a recorder writes it: one `{"t", "data"}` object per line, 2 s apart.
fn trace_text() -> String {
    let mut out = String::new();
    for i in 0..SNAPSHOTS {
        let s = i * 2;
        let _ = write!(out, r#"{{"t":"2026-12-08T10:{:02}:{:02}","data":"#, s / 60, s % 60);
        out.push_str(r#"{"id":0,"Text":"Sensor","Min":"Min","Value":"Value","Max":"Max","ImageURL":"","Children":[{"id":1,"Text":"DESKTOP","Min":"","Value":"","Max":"","ImageURL":"computer.png","Children":["#);
        out.push_str(r#"{"id":2,"Text":"Processor","Min":"","Value":"","Max":"","ImageURL":"","HardwareId":"/cpu/0","Children":["#);
        sensor(&mut out, 3, "CPU Package", "/cpu/0", "Temperature", 0, Some((temperature(i), "°C")));
        out.push(',');
        sensor(&mut out, 4, "CPU Fan", "/cpu/0", "Fan", 1, Some((fan(i), "RPM")));
        out.push_str(r#"]},{"id":5,"Text":"Graphics","Min":"","Value":"","Max":"","ImageURL":"","HardwareId":"/gpu/0","Children":["#);
        sensor(&mut out, 6, "GPU Core", "/gpu/0", "Load", 0, Some((load(i), "%")));
        out.push(',');
        sensor(&mut out, 7, "GPU Fan", "/gpu/0", "Fan", 1, gpu_fan(i).map(|v| (v, "RPM")));
        out.push_str("]}]}]}}\n");
    }
    out
}

/// A sensor's name, unit and values across the whole trace.
struct Figure {
    name: String,
    unit: &'static str,
    values: Vec<Option<f64>>,
    range: Option<(f64, f64)>,
}

fn figures() -> Vec<Figure> {
    let snaps = trace::snapshots(&trace_text()).expect("the card's own trace reads");
    snaps[0]
        .readings
        .iter()
        .map(|first| {
            let values = snaps.iter().map(|s| s.readings.iter().find(|r| r.id == first.id).and_then(|r| r.value)).collect();
            Figure {
                name: first.name.clone(),
                unit: first.kind.unit(),
                values,
                range: (first.kind == Kind::Load).then_some((0.0, 100.0)),
            }
        })
        .collect()
}

fn graph(state: State) -> Cell {
    Cell::new(state, |ui: &mut Ui, _| {
        let figures = figures();
        let series: Vec<Series> =
            figures.iter().map(|f| Series { name: &f.name, unit: f.unit, decimals: 0, values: &f.values, range: f.range }).collect();
        series_graph(ui, "series", &series, SPACE_256).id
    })
}

pub fn blocks() -> Vec<Block> {
    vec![Block::matrix(vec![vec![graph(State::Rest), graph(State::Hover)]])]
}

pub fn card(theme: Theme) -> Card {
    render(theme, blocks())
}
