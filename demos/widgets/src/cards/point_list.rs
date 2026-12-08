//! The Point list card: the point list editor on a fan's curve, at rest with a point selected (grown, in the text
//! colour), under the pointer on another point (grown too), and held on it; then a graphic equaliser's ten bands.
//! The Design System has no preview of it yet: the points are squares on whole pixels and the segments one crisp
//! pixel wide, for the pixel style.

use mere_math::Vec2;
use mere_ui::tokens::{SPACE_96, SPACE_192, SPACE_256};
use mere_ui::{NumberSpec, PointListEdit, Theme, Ui, point_list_edit};

use super::{Block, Card, Cell, State, render};

const PERCENT: NumberSpec = NumberSpec { min: 0.0, max: 100.0, step: 1.0 };
const GAIN: NumberSpec = NumberSpec { min: -12.0, max: 12.0, step: 0.5 };

/// A fan's curve, temperature to speed: its middle point at the canvas's centre, where the harness puts the pointer.
fn fan(selected: usize) -> Cell {
    let state = if selected == 0 { State::Hover } else { State::Rest };
    fan_in(state, selected)
}

fn fan_in(state: State, selected: usize) -> Cell {
    Cell::new(state, move |ui: &mut Ui, _| {
        let mut points = vec![[0.0, 20.0], [30.0, 25.0], [50.0, 50.0], [75.0, 85.0], [100.0, 100.0]];
        let mut edit = PointListEdit { selected, ..PointListEdit::default() };
        point_list_edit(ui, "fan", &mut points, PERCENT, PERCENT, Vec2::new(SPACE_192, SPACE_96), &mut edit).id
    })
}

fn equaliser() -> Cell {
    Cell::new(State::Rest, |ui: &mut Ui, _| {
        let gains = [3.0, 4.5, 2.0, -1.0, -3.5, -2.0, 0.5, 2.5, 5.0, 6.0];
        let mut points: Vec<[f64; 2]> = gains.iter().enumerate().map(|(i, &g)| [i as f64 * 11.0, g]).collect();
        let mut edit = PointListEdit { selected: 4, ..PointListEdit::default() };
        let x = NumberSpec { min: 0.0, max: 99.0, step: 1.0 };
        point_list_edit(ui, "eq", &mut points, x, GAIN, Vec2::new(SPACE_256, SPACE_96), &mut edit).id
    })
}

pub fn blocks() -> Vec<Block> {
    vec![Block::matrix(vec![vec![fan(3), fan(0), fan_in(State::Held, 0)]]), Block::single(equaliser())]
}

pub fn card(theme: Theme) -> Card {
    render(theme, blocks())
}
