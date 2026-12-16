
use mere_app::{Button, Event};
use mere_draw::DrawList;
use mere_math::Vec2;
use mere_layout::{Dim, Insets, Position, Style};
use mere_ui::tokens::{SPACE_48, SPACE_64, SPACE_96};
use mere_ui::{Id, Theme, Ui};

pub mod action_row;
pub mod action;
pub mod action_icon;
pub mod cover;
pub mod detail_tabs;
pub mod fold;
pub mod group;
pub mod help;
pub mod hover_box;
pub mod icon_action;
pub mod immediate_row;
pub mod list_heads;
pub mod list_line;
pub mod list_row;
pub mod menu;
pub mod number_field;
pub mod page_head;
pub mod pixel_font;
pub mod point_list;
pub mod rule;
pub mod scroll_area;
pub mod section;
pub mod stage_template;
pub mod select;
pub mod selection_row;
pub mod selector;
pub mod series_graph;
pub mod split_action;
pub mod stop_action;
pub mod tab_menu;
pub mod tabs;
pub mod text;
pub mod text_field;
pub mod toggle;
pub mod tool_action;
pub mod tooltip;
pub mod trend_row;
pub mod value_row;

pub struct Card {
    pub list: DrawList,
    pub size: (u32, u32),
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum State {
    Rest,
    Hover,
    Held,
    Focus,
}

type Build = Box<dyn Fn(&mut Ui, State) -> Id>;

pub struct Cell {
    pub state: State,
    build: Build,
}

impl Cell {
    pub fn new(state: State, build: impl Fn(&mut Ui, State) -> Id + 'static) -> Cell {
        Cell { state, build: Box::new(build) }
    }
}

pub struct Block {
    rows: Vec<Vec<Option<Cell>>>,
    pub width: Option<f32>,
}

impl Block {
    pub fn matrix(rows: Vec<Vec<Cell>>) -> Block {
        Block { rows: rows.into_iter().map(|r| r.into_iter().map(Some).collect()).collect(), width: None }
    }
    pub fn sparse(rows: Vec<Vec<Option<Cell>>>) -> Block {
        Block { rows, width: None }
    }
    pub fn single(cell: Cell) -> Block {
        Block::matrix(vec![vec![cell]])
    }
    pub fn col_width(mut self, w: f32) -> Block {
        self.width = Some(w);
        self
    }
}

const FRAME: Vec2 = Vec2 { x: 4096.0, y: 4096.0 };

fn at(p: Vec2, w: Option<f32>) -> Style {
    Style {
        position: Position::Absolute,
        inset: Insets { left: Dim::Px(p.x), top: Dim::Px(p.y), right: Dim::Auto, bottom: Dim::Auto },
        w: w.map_or(Dim::Auto, Dim::Px),
        ..Style::default()
    }
}

fn build(ui: &mut Ui, cell: &Cell, p: Vec2, w: Option<f32>) -> (Id, Id) {
    ui.begin_frame(FRAME);
    let mut target = None;
    let root = ui.node("cell", at(p, w), |ui| target = Some((cell.build)(ui, cell.state)));
    ui.end_frame();
    (root, target.expect("a cell builds one widget"))
}

fn size_of(theme: Theme, cell: &Cell, w: Option<f32>) -> Vec2 {
    let mut ui = Ui::new(theme);
    build(&mut ui, cell, Vec2::new(0.0, 0.0), w);
    let (root, _) = build(&mut ui, cell, Vec2::new(0.0, 0.0), w);
    let r = ui.rect(root).expect("the cell was laid out");
    Vec2::new(r.w, r.h)
}

fn paint(theme: Theme, cell: &Cell, p: Vec2, w: Option<f32>, out: &mut DrawList) {
    let mut ui = Ui::new(theme);
    let (_, target) = build(&mut ui, cell, p, w);
    if cell.state != State::Focus {
        build(&mut ui, cell, p, w);
    }
    let r = ui.rect(target).expect("the widget was laid out");
    let c = Vec2::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
    match cell.state {
        State::Rest | State::Focus => {}
        State::Hover => {
            ui.event(&Event::PointerMoved { pos: c });
        }
        State::Held => {
            ui.event(&Event::PointerMoved { pos: c });
            ui.event(&Event::PointerDown { pos: c, button: Button::Left, clicks: 1 });
        }
    }
    ui.begin_frame(FRAME);
    ui.node("cell", at(p, w), |ui| {
        (cell.build)(ui, cell.state);
    });
    out.cmds.extend(ui.end_frame().cmds.iter().cloned());
}

pub fn render(theme: Theme, blocks: Vec<Block>) -> Card {
    let mut sized = Vec::new();
    let mut inner_w: f32 = 0.0;
    let mut inner_h: f32 = 0.0;
    for (bi, b) in blocks.iter().enumerate() {
        let n_cols = b.rows.iter().map(Vec::len).max().unwrap_or(0);
        let mut cols = vec![0.0f32; n_cols];
        let mut rows = vec![0.0f32; b.rows.len()];
        let mut sizes = Vec::new();
        for (ri, row) in b.rows.iter().enumerate() {
            for (ci, c) in row.iter().enumerate() {
                let s = c.as_ref().map_or(Vec2::new(0.0, 0.0), |c| size_of(theme, c, b.width));
                cols[ci] = cols[ci].max(b.width.unwrap_or(s.x).ceil());
                rows[ri] = rows[ri].max(s.y.ceil());
                sizes.push(s);
            }
        }
        let w: f32 = cols.iter().sum::<f32>() + SPACE_48 * n_cols.saturating_sub(1) as f32;
        let h: f32 = rows.iter().sum::<f32>() + SPACE_48 * rows.len().saturating_sub(1) as f32;
        inner_w = inner_w.max(w);
        inner_h += h + if bi > 0 { SPACE_96 } else { 0.0 };
        sized.push((cols, rows, sizes));
    }
    let size = ((inner_w + 2.0 * SPACE_64).ceil() as u32, (inner_h + 2.0 * SPACE_64).ceil() as u32);
    let mut list = DrawList::default();
    let mut y = SPACE_64;
    for (b, (cols, rows, sizes)) in blocks.iter().zip(&sized) {
        let mut k = 0;
        let mut ry = y;
        for (ri, row) in b.rows.iter().enumerate() {
            let mut cx = SPACE_64;
            for (ci, c) in row.iter().enumerate() {
                if let Some(c) = c {
                    let dy = ((rows[ri] - sizes[k].y) / 2.0).floor();
                    paint(theme, c, Vec2::new(cx, ry + dy), b.width, &mut list);
                }
                k += 1;
                cx += cols[ci] + SPACE_48;
            }
            ry += rows[ri] + SPACE_48;
        }
        y += rows.iter().sum::<f32>() + SPACE_48 * rows.len().saturating_sub(1) as f32 + SPACE_96;
    }
    Card { list, size }
}

pub const CARDS: &[(&str, fn(Theme) -> Card)] = &[
    ("action-row", action_row::card),
    ("action", action::card),
    ("action-icon", action_icon::card),
    ("cover", cover::card),
    ("detail-tabs", detail_tabs::card),
    ("fold", fold::card),
    ("group", group::card),
    ("help", help::card),
    ("hover-box", hover_box::card),
    ("icon-action", icon_action::card),
    ("immediate-row", immediate_row::card),
    ("list-heads", list_heads::card),
    ("list-line", list_line::card),
    ("list-row", list_row::card),
    ("menu", menu::card),
    ("number-field", number_field::card),
    ("page-head", page_head::card),
    ("pixel-font", pixel_font::card),
    ("point-list", point_list::card),
    ("rule", rule::card),
    ("scroll-area", scroll_area::card),
    ("section", section::card),
    ("stage-template", stage_template::card),
    ("select", select::card),
    ("selection-row", selection_row::card),
    ("selector", selector::card),
    ("series-graph", series_graph::card),
    ("split-action", split_action::card),
    ("stop-action", stop_action::card),
    ("tab-menu", tab_menu::card),
    ("tabs", tabs::card),
    ("text", text::card),
    ("text-field", text_field::card),
    ("toggle", toggle::card),
    ("tool-action", tool_action::card),
    ("tooltip", tooltip::card),
    ("trend-row", trend_row::card),
    ("value-row", value_row::card),
];

pub fn find(name: &str) -> Option<fn(Theme) -> Card> {
    CARDS.iter().find(|(n, _)| *n == name).map(|(_, f)| *f)
}
