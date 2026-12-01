//! The frame: a grid of cells, what a window has to draw.

/// One cell. Glyph ' ' means nothing is drawn; `cover` false means the entry has not reached the cell yet,
/// so the window shows what is behind it (the desktop); `cover` true and glyph ' ' is black.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub glyph: char,
    pub grey: u8,
    pub cover: bool,
}

pub const EMPTY: Cell = Cell { glyph: ' ', grey: 0, cover: false };

/// Row-major: index = row * cols + col.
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
    /// Cells showing a mark: what an OLED panel keeps lit.
    pub fn lit(&self) -> usize {
        self.cells.iter().filter(|c| c.glyph != ' ').count()
    }
}
