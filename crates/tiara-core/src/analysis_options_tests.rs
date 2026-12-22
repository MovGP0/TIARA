use super::{ERC_MATRIX_SIZE, ErcMatrix, ErcRule};

#[test]
fn built_in_erc_defaults_match_recovered_rule_pairs() {
    let matrix = ErcMatrix::built_in_defaults();
    let error_pairs = [
        (1, 1),
        (1, 3),
        (1, 5),
        (1, 6),
        (1, 7),
        (3, 5),
        (3, 6),
        (3, 7),
    ];
    let warning_pairs = [(0, 8), (1, 2), (2, 2), (2, 3), (6, 7), (7, 7)];
    for row in 0..ERC_MATRIX_SIZE {
        for column in 0..ERC_MATRIX_SIZE {
            let normalized = (row.min(column), row.max(column));
            let expected = if error_pairs.contains(&normalized) {
                ErcRule::Error
            } else if warning_pairs.contains(&normalized) {
                ErcRule::Warning
            } else {
                ErcRule::Blank
            };
            assert_eq!(matrix.rule(row, column), Some(expected));
        }
    }
    let grid = matrix.display_grid();
    assert_eq!(grid[0][1], '.');
    assert_eq!(grid[1][0], ' ');
    assert_eq!(
        grid.iter()
            .flatten()
            .filter(|marker| **marker == '.')
            .count(),
        36
    );
}

#[test]
fn display_grid_commit_skips_duplicate_dots_and_writes_symmetrically() {
    let mut matrix = ErcMatrix::default();
    let mut grid = [[' '; ERC_MATRIX_SIZE]; ERC_MATRIX_SIZE];
    grid[0][1] = '.';
    grid[1][0] = 'E';
    grid[2][2] = 'W';
    matrix.apply_display_grid(&grid);

    assert_eq!(matrix.rule(0, 1), Some(ErcRule::Error));
    assert_eq!(matrix.rule(1, 0), Some(ErcRule::Error));
    assert_eq!(matrix.rule(2, 2), Some(ErcRule::Warning));
}
