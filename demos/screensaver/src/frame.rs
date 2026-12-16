
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub glyph: char,
    pub grey: u8,
}

pub const EMPTY: Cell = Cell { glyph: ' ', grey: 0 };

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub cols: u16,
    pub rows: u16,
    pub cells: Vec<Cell>,
}

impl Frame {
    pub fn new(cols: u16, rows: u16) -> Frame {
        Frame { cols, rows, cells: vec![EMPTY; cols as usize * rows as usize] }
    }
    pub fn at(&self, col: u16, row: u16) -> Cell {
        self.cells[row as usize * self.cols as usize + col as usize]
    }
    pub fn lit(&self) -> usize {
        self.cells.iter().filter(|c| c.glyph != ' ').count()
    }
}
