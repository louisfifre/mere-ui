
use mere_layout::{Dim, Edges};
use mere_ui::{Theme, ToggleOpts, Ui};

use super::{Block, Card, Cell, State, render};

fn wide() -> ToggleOpts {
    ToggleOpts { min_w: Dim::Px(57.6), pad: Edges::vh(5.0, 9.0), disabled: false }
}

fn row(on: bool, base: ToggleOpts) -> Vec<Cell> {
    [(State::Rest, false), (State::Hover, false), (State::Held, false), (State::Rest, true)]
        .into_iter()
        .map(|(state, disabled)| {
            Cell::new(state, move |ui: &mut Ui, _| {
                let mut v = on;
                ui.toggle_with("t", &mut v, "on", "off", ToggleOpts { disabled, ..base }).id
            })
        })
        .collect()
}

pub fn blocks() -> Vec<Block> {
    vec![Block::matrix(vec![
        row(true, ToggleOpts::default()),
        row(false, ToggleOpts::default()),
        row(true, wide()),
        row(false, wide()),
    ])]
}

pub fn card(theme: Theme) -> Card {
    render(theme, blocks())
}
