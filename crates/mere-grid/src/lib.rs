//! A rectangular grid of values addressed by row and column.
//!
//! The grid holds one value per cell and knows nothing of what the value means: a cell an
//! application may take away, or mark, is carried by the value itself (an `Option` or a field).

/// A place in a grid, given by its row and its column.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cell {
    pub row: usize,
    pub col: usize,
}

impl Cell {
    /// Gives the cell at this row and column.
    pub const fn new(row: usize, col: usize) -> Cell {
        Cell { row, col }
    }
}

/// The cell asked for lies outside the grid.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct OutOfBounds(pub Cell);

impl std::fmt::Display for OutOfBounds {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "cell (row {}, col {}) is outside the grid",
            self.0.row, self.0.col
        )
    }
}

impl std::error::Error for OutOfBounds {}

/// A rectangle of values, one per cell, kept row by row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid<T> {
    rows: usize,
    cols: usize,
    values: Vec<T>,
}

impl<T: Clone> Grid<T> {
    /// Gives a grid of this size with every cell holding a copy of `fill`.
    pub fn new(rows: usize, cols: usize, fill: T) -> Grid<T> {
        Grid {
            rows,
            cols,
            values: vec![fill; rows * cols],
        }
    }
}

impl<T> Grid<T> {
    /// Gives the number of rows.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// Gives the number of columns.
    pub fn cols(&self) -> usize {
        self.cols
    }

    /// Tells whether the cell lies inside the grid.
    pub fn contains(&self, cell: Cell) -> bool {
        cell.row < self.rows && cell.col < self.cols
    }

    /// Gives the value of the cell, or nothing when it lies outside.
    pub fn get(&self, cell: Cell) -> Option<&T> {
        let i = self.index(cell)?;
        self.values.get(i)
    }

    /// Gives the value of the cell to change in place, or nothing when it lies outside.
    pub fn get_mut(&mut self, cell: Cell) -> Option<&mut T> {
        let i = self.index(cell)?;
        self.values.get_mut(i)
    }

    /// Puts a value in the cell and gives back the one it held.
    pub fn set(&mut self, cell: Cell, value: T) -> Result<T, OutOfBounds> {
        match self.get_mut(cell) {
            Some(slot) => Ok(std::mem::replace(slot, value)),
            None => Err(OutOfBounds(cell)),
        }
    }

    /// Gives every cell with its value, row by row, left to right.
    pub fn cells(&self) -> impl Iterator<Item = (Cell, &T)> + '_ {
        let cols = self.cols;
        self.values
            .iter()
            .enumerate()
            .map(move |(i, v)| (Cell::new(i / cols, i % cols), v))
    }

    /// Gives the orthogonal neighbours inside the grid: up, left, right, down.
    pub fn neighbours(&self, cell: Cell) -> Vec<Cell> {
        if !self.contains(cell) {
            return Vec::new();
        }
        let candidates = [
            cell.row.checked_sub(1).map(|r| Cell::new(r, cell.col)),
            cell.col.checked_sub(1).map(|c| Cell::new(cell.row, c)),
            cell.col.checked_add(1).map(|c| Cell::new(cell.row, c)),
            cell.row.checked_add(1).map(|r| Cell::new(r, cell.col)),
        ];
        candidates
            .into_iter()
            .flatten()
            .filter(|c| self.contains(*c))
            .collect()
    }

    fn index(&self, cell: Cell) -> Option<usize> {
        if self.contains(cell) {
            Some(cell.row * self.cols + cell.col)
        } else {
            None
        }
    }
}
