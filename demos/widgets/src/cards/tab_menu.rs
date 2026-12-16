
use mere_app::Event;
use mere_layout::{Dim, Style};
use mere_ui::tokens::GAP_TIGHT;
use mere_ui::{LIST_PAD, LIST_ROW, TabMenuRow, Theme, Ui, strip_style};

use super::select::{Probe, centre, click};
use super::{Block, Card, Cell, State, render};

fn room(rows: usize) -> f32 {
    GAP_TIGHT + rows as f32 * LIST_ROW + 2.0 * LIST_PAD
}

fn rows() -> Vec<TabMenuRow> {
    vec![
        TabMenuRow { text: "Option one".into(), disabled: true },
        TabMenuRow { text: "Option two".into(), disabled: false },
        TabMenuRow { text: "Option three".into(), disabled: false },
    ]
}

fn trigger(state: State, open: bool) -> Cell {
    let rows = rows();
    let probe = Probe::new();
    Cell::new(state, move |ui: &mut Ui, _| {
        let due = if open { probe.due(ui) } else { None };
        if let Some(r) = due {
            click(ui, centre(r));
        }
        let mut id = None;
        let column = Style { column: true, ..Style::default() };
        ui.node("cell", column, |ui| {
            ui.node("strip", strip_style(), |ui| {
                let r = ui.tab_menu("menu", "Label", &rows);
                probe.set(r.resp.id);
                id = Some(r.resp.id);
            });
            ui.node("room", Style { h: Dim::Px(room(rows.len())), w: Dim::Px(1.0), ..Style::default() }, |_| {});
        });
        if due.is_some() {
            ui.event(&Event::PointerLeft);
        }
        id.unwrap()
    })
}

pub fn blocks() -> Vec<Block> {
    vec![Block::matrix(vec![vec![trigger(State::Rest, false), trigger(State::Hover, false), trigger(State::Rest, true)]])]
}

pub fn card(theme: Theme) -> Card {
    render(theme, blocks())
}
