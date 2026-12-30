use crate::{Complex64 as C, Error, Pivoting};

mod program;
pub use program::MatrixExecution;
mod sparse;
use sparse::Sparse;
pub use sparse::{Layout, LocalSolverStats, SparseStats};

pub const fn use_sparse(size: usize) -> bool {
    size > 128
}

#[derive(Clone)]
enum Storage {
    Dense(Vec<Vec<C>>),
    Sparse(Sparse),
}

/// Augmented MNA equations. Index zero is reserved for the reference node.
/// Branch variables follow the node voltages.
#[derive(Clone)]
pub struct Matrix {
    storage: Storage,
    size: usize,
}

impl Matrix {
    pub fn new(size: usize) -> Result<Self, Error> {
        Self::for_circuit(size, None)
    }

    pub fn for_circuit(
        size: usize,
        layout: Option<&std::sync::Arc<Layout>>,
    ) -> Result<Self, Error> {
        if size > crate::MAX_SPARSE_UNKNOWNS + 1 {
            return Err(Error::TooLarge(size - 1));
        }
        Ok(Self {
            storage: if use_sparse(size) || layout.is_some() {
                let mut matrix = Sparse::new(size);
                matrix.local = layout.cloned();
                Storage::Sparse(matrix)
            } else {
                Storage::Dense(vec![vec![C::ZERO; size + 1]; size])
            },
            size,
        })
    }
}

impl StampTarget for Matrix {
    fn add(&mut self, row: usize, col: usize, value: C) {
        if row != 0 && col != 0 {
            match &mut self.storage {
                Storage::Dense(rows) => rows[row][col] += value,
                Storage::Sparse(matrix) => matrix.add(row, col, value),
            }
        }
    }

    fn source(&mut self, row: usize, value: C) {
        self.add(row, self.size, value);
    }
}

/// Devices only contribute coefficients. A worker can record the same
/// additions privately without access to the shared matrix or its solver.
pub trait StampTarget {
    fn add(&mut self, row: usize, col: usize, value: C);
    fn source(&mut self, row: usize, value: C);

    fn branch(&mut self, p: usize, n: usize, b: usize) {
        self.add(p, b, C::ONE);
        self.add(n, b, -C::ONE);
        self.add(b, p, C::ONE);
        self.add(b, n, -C::ONE);
    }

    fn transconductance(&mut self, p: usize, n: usize, a: usize, b: usize, gain: C) {
        self.add(p, a, gain);
        self.add(p, b, -gain);
        self.add(n, a, -gain);
        self.add(n, b, gain);
    }
}

impl Matrix {
    // Differential output sensitivity. Solve Aᵀz=e_p−e_n so the response to
    // any complex excitation b is zᵀb. No complex conjugation is needed.
    pub fn adjoint(
        mut self,
        names: &[&str],
        p: usize,
        n: usize,
        pivoting: Pivoting,
        execution: Option<&MatrixExecution>,
    ) -> Result<Vec<C>, Error> {
        match &mut self.storage {
            Storage::Sparse(matrix) => matrix.transpose()?,
            Storage::Dense(rows) => {
                for i in 1..self.size {
                    let (top, bottom) = rows.split_at_mut(i);
                    let row = &mut bottom[0];
                    row[self.size] = C::ZERO;
                    for j in 1..i {
                        std::mem::swap(&mut row[j], &mut top[j][i]);
                    }
                }
            }
        }
        self.source(p, C::ONE);
        self.source(n, -C::ONE);
        self.solve(names, pivoting, execution)
    }

    pub fn solve(
        self,
        names: &[&str],
        pivoting: Pivoting,
        execution: Option<&MatrixExecution>,
    ) -> Result<Vec<C>, Error> {
        let solution = match self.storage {
            Storage::Dense(rows) => solve_dense(rows, names, pivoting, execution)?,
            Storage::Sparse(matrix) => matrix.solve(names, pivoting, execution)?,
        };
        if let Some(mode) = execution {
            mode.record_solve();
        }
        Ok(solution)
    }
}

fn solve_dense(
    mut rows: Vec<Vec<C>>,
    names: &[&str],
    pivoting: Pivoting,
    execution: Option<&MatrixExecution>,
) -> Result<Vec<C>, Error> {
    let size = rows.len();
    let program = execution.and_then(|mode| mode.program(size));
    for (k, name) in names.iter().enumerate().skip(1) {
        let pivot = k + pivoting.select(name, size - k, |i, j| rows[k + i][k + j].norm())?;
        rows.swap(k, pivot);
        let (top, below) = rows.split_at_mut(k + 1);
        let row = &top[k];
        // Compile only after the actual numeric pivot is known. The
        // right-hand side can change independently of the coefficients.
        let code = program.map(|plan| plan.row(k, row, size));
        for next in below {
            if next[k] == C::ZERO {
                continue;
            }
            let scale = next[k].fdiv(row[k]);
            if let Some(code) = &code
                && scale.is_finite()
            {
                code.eliminate(row, next, scale);
                next[size] -= scale * row[size];
                continue;
            }
            for (value, coefficient) in next[k + 1..].iter_mut().zip(&row[k + 1..]) {
                *value -= scale * coefficient;
            }
        }
    }
    let mut x = vec![C::ZERO; size];
    for i in (1..size).rev() {
        let row = &rows[i];
        let mut rhs = row[size];
        for j in i + 1..size {
            rhs -= row[j] * x[j];
        }
        x[i] = rhs.fdiv(row[i]);
        if !x[i].is_finite() {
            return Err(Error::NonFinite);
        }
    }
    Ok(x)
}

#[cfg(test)]
mod tests;
