use super::*;

mod large;

const NAMES: &[&str] = &["0", "a", "b", "c"];

fn system(first: C, extra: C, x: &[C]) -> Result<Matrix, Error> {
    let mut m = Matrix::new(NAMES.len())?;
    for (i, row) in [
        [first, extra, C::ONE],
        [C::ONE, C::new(4., 1.), C::ZERO],
        [C::ONE, C::ZERO, C::new(2., -1.)],
    ]
    .into_iter()
    .enumerate()
    {
        for (j, value) in row.into_iter().enumerate() {
            m.add(i + 1, j + 1, value);
            m.source(i + 1, value * x[j + 1]);
        }
    }
    Ok(m)
}

#[test]
fn matrix_rechecks_pivots_fill_in_and_transposed_noise_equations() -> Result<(), Error> {
    let direct = MatrixExecution::new(false);
    let compiled = MatrixExecution::new(true);
    let pivot = Pivoting::default();
    for (diagonal, extra) in [(3., C::ZERO), (4., C::new(0., 2.)), (0., C::ZERO)] {
        let x = [C::ZERO, C::new(2., -1.), C::new(diagonal, 1.), -C::ONE];
        let build = || system(C::new(diagonal, 0.), extra, &x);
        let solution = build()?.solve(NAMES, pivot, Some(&compiled))?;
        assert_eq!(solution, build()?.solve(NAMES, pivot, Some(&direct))?);
        for (actual, expected) in solution.into_iter().zip(x) {
            assert!((actual - expected).norm() < 1e-12);
        }
        assert_eq!(
            build()?.adjoint(NAMES, 1, 3, pivot, Some(&compiled))?,
            build()?.adjoint(NAMES, 1, 3, pivot, Some(&direct))?
        );
    }
    assert_eq!(direct.solves(), 6);
    assert_eq!(compiled.solves(), 6);
    Ok(())
}

#[test]
fn matrix_errors_are_preserved_and_failed_solves_are_not_counted() -> Result<(), Error> {
    let pivot = Pivoting::new(None, Some(0.5))?;
    for enabled in [false, true] {
        let mode = MatrixExecution::new(enabled);
        for value in [0., 0.25, f64::NAN] {
            let solve = |execution| {
                let mut m = Matrix::new(2)?;
                m.add(1, 1, C::new(value, 0.));
                m.solve(&NAMES[..2], pivot, execution)
            };
            let error = solve(None);
            assert!(error.is_err());
            assert_eq!(solve(Some(&mode)), error);
        }
        assert_eq!(mode.solves(), 0);
    }
    Ok(())
}
