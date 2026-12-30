//! Independent equations for sparse ordering, fill and transpose solves.
use super::{C, Error, Matrix, MatrixExecution, Pivoting};
use crate::matrix::StampTarget;

const N: usize = 1024;
const NAMES: &[&str] = &["node"; N + 1];

const fn next(i: usize) -> usize {
    i % N + 1
}

const fn scale(i: usize) -> f64 {
    if i.is_multiple_of(2) { 1e12 } else { 1e-12 }
}

const fn expected(i: usize) -> C {
    if i.is_multiple_of(3) {
        C::new(1., -2.)
    } else {
        C::new(-3., 1.)
    }
}

const A: C = C::new(4., 2.);
// Keep |B/A|^N representable so the last wraparound fill cannot underflow.
const B: C = C::new(-3., 1.);

fn drive(i: usize) -> C {
    (A * expected(i) + B * expected(next(i))) * scale(i)
}

#[test]
fn scaled_complex_ring_has_linear_fill_and_independent_transpose_order() -> Result<(), Error> {
    let mut ring = Matrix::new(N + 1)?;
    for i in 1..=N {
        ring.add(i, i, A * scale(i));
        ring.add(i, next(i), B * scale(i));
        ring.source(i, drive(i));
    }
    // Permit both scales to compete. Each diagonal is largest in its row.
    let policy = Pivoting::new(Some(1e-26), None)?;
    let mode = MatrixExecution::new(true);
    for pass in 0..2 {
        let x = ring.clone().solve(NAMES, policy, Some(&mode))?;
        for i in 1..=N {
            let residual = A * x[i] + B * x[next(i)] - drive(i) / scale(i);
            assert!(residual.norm() < 1e-12, "{i}: {residual}");
            assert!((x[i] - expected(i)).norm() < 1e-12);
        }
        // Every pivot except the last two extends the wraparound row by
        // exactly one entry. The final two columns already form a full block.
        if pass == 0 {
            assert_eq!(mode.sparse_stats().fill_ins, N - 2);
        }
        let z = ring.clone().adjoint(NAMES, 3, 4, policy, Some(&mode))?;
        let response: C = (1..=N).map(|i| z[i] * drive(i)).sum();
        assert!((response - expected(3) + expected(4)).norm() < 1e-12);
        assert_eq!(mode.sparse_stats().reuses, 2 * pass);
    }
    Ok(())
}

// The first two equations are a*x + b*y = 2a - b and x + y = 1.
// Identity rows force reuse through a long prefix before this block.
fn block(a: f64, b: f64) -> Result<Matrix, Error> {
    let mut m = Matrix::new(N + 1)?;
    for i in 3..=N {
        m.add(i, i, C::ONE);
    }
    m.add(1, 1, C::from(a));
    m.add(1, 2, C::from(b));
    m.add(2, 1, C::ONE);
    m.add(2, 2, C::ONE);
    m.source(1, C::from(a.mul_add(2., -b)));
    m.source(2, C::ONE);
    Ok(m)
}

#[test]
fn changing_policy_values_or_pattern_rechecks_cached_pivots() -> Result<(), Error> {
    let mode = MatrixExecution::new(false);
    let scaled = Pivoting::new(Some(0.5), None)?;
    let ordinary = Pivoting::default();
    for (a, b, policy, reuses) in [
        (2., 1024., ordinary, 0),
        (2., 2048., ordinary, 1),
        (2., 2048., scaled, 1), // row two now wins on scale
        (2., 4096., scaled, 2),
        (4., 4096., scaled, 2), // row two no longer meets PIVREL
        (4., 0., scaled, 2),    // the nonzero pattern changed
        (8., 0., scaled, 3),
    ] {
        let x = block(a, b)?.solve(NAMES, policy, Some(&mode))?;
        assert!((x[1] - C::from(2.)).norm() < 1e-12);
        assert!((x[2] + C::ONE).norm() < 1e-12);
        assert_eq!(mode.sparse_stats().reuses, reuses);
    }
    Ok(())
}

#[test]
fn failed_solves_preserve_the_last_usable_plan() -> Result<(), Error> {
    let mode = MatrixExecution::new(false);
    let run = |matrix: Matrix, policy| matrix.solve(NAMES, policy, Some(&mode));
    let default = Pivoting::default();
    let good = run(block(2., 8.)?, default)?;
    assert!(matches!(
        run(block(2., 2.)?, default),
        Err(Error::Singular(_))
    ));
    assert_eq!(
        run(block(f64::INFINITY, 2.)?, default),
        Err(Error::NonFinite)
    );
    let mut cancelled = block(2., 8.)?;
    cancelled.add(1, 1, C::from(-2.));
    cancelled.add(2, 1, -C::ONE);
    assert!(matches!(run(cancelled, default), Err(Error::Singular(_))));
    let mut weak = block(2., 8.)?;
    weak.add(3, 3, C::from(-0.75));
    assert!(matches!(
        run(weak, Pivoting::new(None, Some(0.5))?),
        Err(Error::Pivot(_))
    ));
    assert_eq!(run(block(2., 8.)?, default)?, good);
    assert_eq!(mode.solves(), 2);
    assert_eq!(mode.sparse_stats().reuses, 1);
    Ok(())
}
