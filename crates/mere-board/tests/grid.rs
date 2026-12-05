use mere_board::{Cell, Grid, OutOfBounds};

#[test]
fn new_fills_every_cell_and_keeps_its_size() {
    let g = Grid::new(2, 3, 7);
    assert_eq!(g.rows(), 2);
    assert_eq!(g.cols(), 3);
    assert_eq!(g.cells().count(), 6);
    assert!(g.cells().all(|(_, v)| *v == 7));
}

#[test]
fn contains_only_cells_inside() {
    let g = Grid::new(2, 3, 0);
    assert!(g.contains(Cell::new(1, 2)));
    assert!(!g.contains(Cell::new(2, 0)));
    assert!(!g.contains(Cell::new(0, 3)));
}

#[test]
fn get_outside_is_none() {
    let mut g = Grid::new(2, 3, 0);
    assert!(g.get(Cell::new(2, 0)).is_none());
    assert!(g.get_mut(Cell::new(2, 0)).is_none());
}

#[test]
fn set_returns_the_previous_value_and_get_reads_the_new() {
    let mut g = Grid::new(2, 3, 7);
    assert_eq!(g.set(Cell::new(1, 1), 9), Ok(7));
    assert_eq!(g.get(Cell::new(1, 1)), Some(&9));
}

#[test]
fn set_outside_is_an_error_and_changes_nothing() {
    let mut g = Grid::new(2, 3, 7);
    let before = g.clone();
    assert_eq!(
        g.set(Cell::new(5, 5), 1),
        Err(OutOfBounds(Cell::new(5, 5)))
    );
    assert_eq!(g, before);
}

#[test]
fn get_mut_changes_the_value_in_place() {
    let mut g = Grid::new(2, 3, 7);
    *g.get_mut(Cell::new(0, 2)).unwrap() = 4;
    assert_eq!(g.get(Cell::new(0, 2)), Some(&4));
}

#[test]
fn cells_go_row_by_row() {
    let g = Grid::new(2, 2, 0);
    let order: Vec<Cell> = g.cells().map(|(c, _)| c).collect();
    assert_eq!(
        order,
        vec![
            Cell::new(0, 0),
            Cell::new(0, 1),
            Cell::new(1, 0),
            Cell::new(1, 1)
        ]
    );
}

#[test]
fn neighbours_of_an_inner_cell_are_four() {
    let g = Grid::new(3, 3, 0);
    assert_eq!(
        g.neighbours(Cell::new(1, 1)),
        vec![
            Cell::new(0, 1),
            Cell::new(1, 0),
            Cell::new(1, 2),
            Cell::new(2, 1)
        ]
    );
}

#[test]
fn neighbours_of_a_corner_stay_inside() {
    let g = Grid::new(3, 3, 0);
    assert_eq!(
        g.neighbours(Cell::new(0, 0)),
        vec![Cell::new(0, 1), Cell::new(1, 0)]
    );
    assert_eq!(
        g.neighbours(Cell::new(2, 2)),
        vec![Cell::new(1, 2), Cell::new(2, 1)]
    );
}

#[test]
fn neighbours_of_a_cell_outside_are_none() {
    let g = Grid::new(3, 3, 0);
    assert!(g.neighbours(Cell::new(3, 3)).is_empty());
}

#[test]
fn an_empty_grid_holds_no_cell() {
    let g = Grid::new(0, 4, 0);
    assert_eq!(g.cells().count(), 0);
    assert!(!g.contains(Cell::new(0, 0)));
}

#[test]
fn a_value_can_mark_a_taken_away_cell() {
    let mut g: Grid<Option<u8>> = Grid::new(2, 2, Some(1));
    g.set(Cell::new(0, 1), None).unwrap();
    assert_eq!(g.cells().filter(|(_, v)| v.is_some()).count(), 3);
}
