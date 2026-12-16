
use mere_layout::{Dim, Insets, Position, Style};
use mere_ui::tokens::SPACE_4;
use mere_ui::{MARK_SIZE, MarkOpts, Selector, SelectorOpts, Theme, Ui};

use super::{Block, Card, Cell, State, render};

fn marks(kind: Selector, selected: bool) -> Vec<Cell> {
    let looks = [
        MarkOpts::default(),
        MarkOpts { lit: true, ..MarkOpts::default() },
        MarkOpts { on_selection: true, ..MarkOpts::default() },
        MarkOpts { disabled: true, ..MarkOpts::default() },
    ];
    looks
        .into_iter()
        .map(|look| {
            Cell::new(State::Rest, move |ui: &mut Ui, _| {
                if !look.on_selection {
                    return ui.node("atom", Style::default(), |ui| ui.selector_mark(kind, selected, look));
                }
                let fill = ui.theme().select;
                let side = Dim::Px(MARK_SIZE + 2.0 * SPACE_4);
                ui.node("atom", Style { position: Position::Relative, ..Style::default() }, |ui| {
                    ui.fill(Style { w: side, h: side, ..Style::default() }, fill);
                    let inset = Insets { left: Dim::Px(SPACE_4), top: Dim::Px(SPACE_4), right: Dim::Auto, bottom: Dim::Auto };
                    ui.node("over", Style { position: Position::Absolute, inset, ..Style::default() }, |ui| ui.selector_mark(kind, selected, look));
                })
            })
        })
        .collect()
}

fn labelled(kind: Selector, selected: bool) -> Vec<Cell> {
    [(State::Rest, false), (State::Hover, false), (State::Held, false), (State::Rest, true)]
        .into_iter()
        .map(|(state, disabled)| Cell::new(state, move |ui: &mut Ui, _| ui.selector("s", "Option", kind, selected, SelectorOpts { disabled }).id))
        .collect()
}

fn group() -> Cell {
    Cell::new(State::Rest, |ui: &mut Ui, _| {
        let mut first = None;
        ui.node("group", Style { column: true, ..Style::default() }, |ui| {
            for (i, size) in ["Small", "Medium", "Large"].into_iter().enumerate() {
                let id = ui.selector(&format!("s{i}"), size, Selector::Single, i == 1, SelectorOpts::default()).id;
                first.get_or_insert(id);
            }
        });
        first.unwrap()
    })
}

pub fn blocks() -> Vec<Block> {
    let (multiple, single) = (Selector::Multiple, Selector::Single);
    vec![
        Block::matrix(vec![marks(multiple, false), marks(multiple, true), marks(single, false), marks(single, true)]),
        Block::matrix(vec![labelled(multiple, false), labelled(multiple, true), labelled(single, false), labelled(single, true)]),
        Block::single(group()),
    ]
}

pub fn card(theme: Theme) -> Card {
    render(theme, blocks())
}
