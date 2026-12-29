use crate::{Complex64 as C, Error, Pivoting};

mod program;
pub use program::MatrixExecution;

/// Augmented MNA equations. Index zero is reserved for the reference node.
/// Branch variables follow the node voltages.
#[derive(Clone)]
pub struct Matrix {
    rows: Vec<Vec<C>>,
    size: usize,
}

impl Matrix {
    pub fn new(size: usize) -> Result<Self, Error> {
        // Bound the allocation until sparse factorization is available.
        if size > crate::MAX_DENSE_UNKNOWNS + 1 {
            return Err(Error::TooLarge(size - 1));
        }
        Ok(Self {
            rows: vec![vec![C::ZERO; size + 1]; size],
            size,
        })
    }

    pub fn add(&mut self, row: usize, col: usize, value: C) {
        if row != 0 && col != 0 {
            self.rows[row][col] += value;
        }
    }

    pub fn source(&mut self, row: usize, value: C) {
        self.add(row, self.size, value);
    }

    pub fn branch(&mut self, p: usize, n: usize, b: usize) {
        self.add(p, b, C::ONE);
        self.add(n, b, -C::ONE);
        self.add(b, p, C::ONE);
        self.add(b, n, -C::ONE);
    }

    pub fn transconductance(&mut self, p: usize, n: usize, a: usize, b: usize, gain: C) {
        self.add(p, a, gain);
        self.add(p, b, -gain);
        self.add(n, a, -gain);
        self.add(n, b, gain);
    }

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
        for i in 1..self.size {
            let (top, bottom) = self.rows.split_at_mut(i);
            let row = &mut bottom[0];
            row[self.size] = C::ZERO;
            for j in 1..i {
                std::mem::swap(&mut row[j], &mut top[j][i]);
            }
        }
        self.source(p, C::ONE);
        self.source(n, -C::ONE);
        self.solve(names, pivoting, execution)
    }

    pub fn solve(
        mut self,
        names: &[&str],
        pivoting: Pivoting,
        execution: Option<&MatrixExecution>,
    ) -> Result<Vec<C>, Error> {
        let program = execution.and_then(|mode| mode.program(self.size));
        for (k, name) in names.iter().enumerate().skip(1) {
            let pivot =
                k + pivoting.select(name, self.size - k, |i, j| self.rows[k + i][k + j].norm())?;
            self.rows.swap(k, pivot);
            let (top, below) = self.rows.split_at_mut(k + 1);
            let row = &top[k];
            // Compile only after the actual numeric pivot is known. The
            // right-hand side can change independently of the coefficients.
            let code = program.map(|plan| plan.row(k, row, self.size));
            for next in below {
                if next[k] == C::ZERO {
                    continue;
                }
                let scale = next[k].fdiv(row[k]);
                if let Some(code) = &code
                    && scale.is_finite()
                {
                    code.eliminate(row, next, scale);
                    next[self.size] -= scale * row[self.size];
                    continue;
                }
                for (value, coefficient) in next[k + 1..].iter_mut().zip(&row[k + 1..]) {
                    *value -= scale * coefficient;
                }
            }
        }
        let mut x = vec![C::ZERO; self.size];
        for i in (1..self.size).rev() {
            let row = &self.rows[i];
            let mut rhs = row[self.size];
            for j in i + 1..self.size {
                rhs -= row[j] * x[j];
            }
            x[i] = rhs.fdiv(row[i]);
            if !x[i].is_finite() {
                return Err(Error::NonFinite);
            }
        }
        if let Some(mode) = execution {
            mode.record_solve();
        }
        Ok(x)
    }
}

#[cfg(test)]
mod tests;
