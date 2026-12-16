
use mere_app::Cursor;
use mere_draw::{Cmd, DrawList};
use mere_layout::{Dim, Style};
use mere_math::{Rect, Vec2};

use crate::id::Id;
use crate::list::PLOT_H;
use crate::tokens::{GAP, POINT_HALF};
use crate::ui::Ui;

pub struct Series<'a> {
    pub name: &'a str,
    pub unit: &'a str,
    pub decimals: usize,
    pub values: &'a [Option<f64>],
    pub range: Option<(f64, f64)>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SeriesResp {
    pub id: Id,
    pub pointed: Option<usize>,
}

fn x_of(i: usize, len: usize, w: f32) -> f32 {
    if len < 2 { 0.5 } else { (i as f32 * (w - 1.0) / (len - 1) as f32).round() + 0.5 }
}

fn y_of(share: f64, h: f32) -> f32 {
    ((1.0 - share as f32) * (h - 1.0)).round() + 0.5
}

fn axis(values: &[Option<f64>], range: Option<(f64, f64)>) -> Option<(f64, f64)> {
    let (lo, hi) = match range {
        Some(r) => r,
        None => {
            let mut known = values.iter().flatten().copied();
            let first = known.next()?;
            known.fold((first, first), |(lo, hi), v| (lo.min(v), hi.max(v)))
        }
    };
    Some(if hi - lo < 1e-9 { (lo - 1.0, hi + 1.0) } else { (lo, hi) })
}

pub fn series_lines(values: &[Option<f64>], range: Option<(f64, f64)>, w: f32, h: f32) -> Vec<Vec<Vec2>> {
    let mut lines: Vec<Vec<Vec2>> = Vec::new();
    let Some((lo, hi)) = axis(values, range) else { return lines };
    let mut open = false;
    for (i, v) in values.iter().enumerate() {
        match v {
            Some(v) => {
                let p = Vec2::new(x_of(i, values.len(), w), y_of((v - lo) / (hi - lo), h));
                if open {
                    lines.last_mut().expect("a run is open").push(p);
                } else {
                    lines.push(vec![p]);
                    open = true;
                }
            }
            None => open = false,
        }
    }
    lines
}

pub fn series_graph(ui: &mut Ui, key: &str, series: &[Series], width: f32) -> SeriesResp {
    let len = series.iter().map(|s| s.values.len()).max().unwrap_or(0);
    let (muted, text) = (ui.theme().muted, ui.theme().text);
    let style = Style { column: true, w: Dim::Px(width), gap: Vec2::new(0.0, GAP), ..Style::default() };
    let mut pointed = None;
    let id = ui.hover_area(key, style, |ui, share| {
        if let Some(share) = share {
            ui.want_cursor(Cursor::Crosshair);
            if len >= 2 {
                pointed = Some((share as f64 * (len - 1) as f64).round().clamp(0.0, (len - 1) as f64) as usize);
            }
        }
        for (n, s) in series.iter().enumerate() {
            let at = pointed.or(s.values.len().checked_sub(1));
            let value = at.and_then(|i| s.values.get(i).copied().flatten());
            let mut value_text = match value {
                Some(v) => format!("{v:.d$}", d = s.decimals),
                None => "\u{2014}".to_string(),
            };
            if value.is_some() && !s.unit.is_empty() {
                value_text.push(' ');
                value_text.push_str(s.unit);
            }

            let mut list = DrawList::default();
            if let Some(i) = pointed {
                let x = x_of(i, len, width);
                list.crisp_polyline(&[Vec2::new(x, 0.5), Vec2::new(x, PLOT_H - 0.5)], muted);
            }
            let bounds = Rect::new(0.0, 0.0, width, PLOT_H);
            for line in series_lines(s.values, s.range, width, PLOT_H) {
                list.crisp_polyline_in(&line, bounds, text);
            }
            if let (Some(i), Some(v)) = (pointed, pointed.and_then(|i| s.values.get(i).copied().flatten())) {
                if let Some((lo, hi)) = axis(s.values, s.range) {
                    let (x, y) = (x_of(i, s.values.len(), width), y_of((v - lo) / (hi - lo), PLOT_H));
                    let (cx, cy) = (x.floor(), y.floor());
                    list.fill(Rect::new(cx - POINT_HALF, cy - POINT_HALF, 2.0 * POINT_HALF + 1.0, 2.0 * POINT_HALF + 1.0), text);
                }
            }
            let cmds: Vec<Cmd> = list.cmds;
            ui.trend_row(&format!("s{n}"), s.name, &value_text, cmds);
        }
    });
    SeriesResp { id, pointed }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn some(v: &[f64]) -> Vec<Option<f64>> {
        v.iter().map(|&v| Some(v)).collect()
    }

    #[test]
    fn a_gap_splits_the_line_in_two_runs() {
        let v = [Some(1.0), Some(2.0), None, Some(3.0), Some(1.5), Some(2.5)];
        let lines = series_lines(&v, None, 60.0, 32.0);
        assert_eq!(lines.iter().map(Vec::len).collect::<Vec<_>>(), [2, 3]);
        assert!(series_lines(&[None, None], None, 60.0, 32.0).is_empty());
        assert!(series_lines(&[], None, 60.0, 32.0).is_empty());
        assert_eq!(series_lines(&[None, Some(1.0), None], None, 60.0, 32.0).iter().map(Vec::len).collect::<Vec<_>>(), [1]);
    }

    #[test]
    fn the_ends_sit_at_the_edges_and_the_extremes_at_the_top_and_bottom() {
        let lines = series_lines(&some(&[5.0, 9.0, 2.0, 7.0]), None, 60.0, 32.0);
        let l = &lines[0];
        assert_eq!((l[0].x, l[3].x), (0.5, 59.5));
        assert_eq!(l[2].y, 31.5);
        assert_eq!(l[1].y, 0.5);
        assert_eq!(series_lines(&some(&[3.0]), None, 60.0, 32.0)[0][0].x, 0.5);
    }

    #[test]
    fn a_flat_series_sits_in_the_middle_row() {
        let l = &series_lines(&some(&[4.0, 4.0, 4.0]), None, 60.0, 32.0)[0];
        assert!(l.iter().all(|p| p.y == 16.5), "{l:?}");
    }

    #[test]
    fn a_value_beyond_a_fixed_range_lands_outside_the_plot() {
        let l = &series_lines(&some(&[50.0, 130.0, -30.0]), Some((0.0, 100.0)), 60.0, 32.0)[0];
        assert!(l[1].y < 0.0 && l[2].y > 32.0, "{l:?}");
    }

    #[test]
    fn every_coordinate_is_a_whole_number_plus_a_half() {
        let v = [Some(0.3), Some(7.7), None, Some(2.1), Some(9.9), Some(4.4), Some(1.0)];
        for line in series_lines(&v, None, 97.0, 32.0) {
            for p in line {
                assert_eq!((p.x.fract(), p.y.fract()), (0.5, 0.5), "{p:?}");
            }
        }
    }
}
