
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cell {
    pub row: usize,
    pub col: usize,
}

impl Cell {
    pub const fn new(row: usize, col: usize) -> Cell {
        Cell { row, col }
    }
}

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid<T> {
    rows: usize,
    cols: usize,
    values: Vec<T>,
}

impl<T: Clone> Grid<T> {
    pub fn new(rows: usize, cols: usize, fill: T) -> Grid<T> {
        Grid {
            rows,
            cols,
            values: vec![fill; rows * cols],
        }
    }
}

impl<T> Grid<T> {
    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn contains(&self, cell: Cell) -> bool {
        cell.row < self.rows && cell.col < self.cols
    }

    pub fn get(&self, cell: Cell) -> Option<&T> {
        let i = self.index(cell)?;
        self.values.get(i)
    }

    pub fn get_mut(&mut self, cell: Cell) -> Option<&mut T> {
        let i = self.index(cell)?;
        self.values.get_mut(i)
    }

    pub fn set(&mut self, cell: Cell, value: T) -> Result<T, OutOfBounds> {
        match self.get_mut(cell) {
            Some(slot) => Ok(std::mem::replace(slot, value)),
            None => Err(OutOfBounds(cell)),
        }
    }

    pub fn cells(&self) -> impl Iterator<Item = (Cell, &T)> + '_ {
        let cols = self.cols;
        self.values
            .iter()
            .enumerate()
            .map(move |(i, v)| (Cell::new(i / cols, i % cols), v))
    }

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
