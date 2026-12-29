//! Real and complex linear systems. Track coefficients algebraically in postfix order so
//! a nonlinear expression can never masquerade as a linear set of samples.
use super::{Complex64, Expr, Frame, Operation, Result, Runtime, Token, checked, complex_binary};

#[cfg(test)]
mod tests;

struct Affine {
    terms: Vec<Complex64>,
    offset: Complex64,
}

impl Affine {
    fn scalar(size: usize, value: Complex64) -> Self {
        Self {
            terms: vec![Complex64::ZERO; size],
            offset: value,
        }
    }

    fn constant(&self) -> bool {
        self.terms.iter().all(|&x| x == Complex64::ZERO)
    }

    fn subtract_or_add(mut self, op: Token<'_>, rhs: &Self) -> Result<Self> {
        for (lhs, right) in self.terms.iter_mut().zip(&rhs.terms) {
            *lhs = complex_binary(op, *lhs, *right)?;
        }
        self.offset = complex_binary(op, self.offset, rhs.offset)?;
        Ok(self)
    }

    fn scale(mut self, op: Token<'_>, factor: Complex64) -> Result<Self> {
        for term in &mut self.terms {
            *term = complex_binary(op, *term, factor)?;
        }
        self.offset = complex_binary(op, self.offset, factor)?;
        Ok(self)
    }

    fn combine(self, op: Token<'_>, rhs: Self) -> Result<Self> {
        match op.text {
            "+" | "-" => self.subtract_or_add(op, &rhs),
            "*" | "/" if rhs.constant() => self.scale(op, rhs.offset),
            "*" if self.constant() => rhs.scale(op, self.offset),
            _ if self.constant() && rhs.constant() => Ok(Self::scalar(
                self.terms.len(),
                complex_binary(op, self.offset, rhs.offset)?,
            )),
            "^" if rhs.constant() && rhs.offset == Complex64::ONE => Ok(self),
            "^" if rhs.constant() && rhs.offset == Complex64::ZERO => {
                Ok(Self::scalar(self.terms.len(), Complex64::ONE))
            }
            _ => Err(op.error(format!("Nonlinear '{}' in Sys equation.", op.text))),
        }
    }
}

impl Runtime<'_> {
    pub(super) fn solve(
        &mut self,
        at: Token<'_>,
        names: &[String],
        equations: &[(Expr<'_>, Expr<'_>)],
        frame: &mut Frame,
    ) -> Result<()> {
        // The parser enforces a square system of 1..=64 distinct unknowns.
        // Check every destination before making the first assignment.
        for name in names {
            self.check_assignment(frame, name, at)?;
        }

        // Calls inside a coefficient must not capture an earlier value of an
        // unknown via a global, nor write state while we build the matrix.
        let previous = names
            .iter()
            .map(|name| {
                (
                    self.globals.remove_entry(name),
                    frame.locals.remove_entry(name),
                )
            })
            .collect::<Vec<_>>();
        // Hide snapshot values too, including inside nested coefficient calls.
        let outer = self.solving.len();
        self.solving.extend_from_slice(names);
        self.sampling += 1;
        let matrix = self.equations(at, names, equations, frame);
        self.sampling -= 1;
        self.solving.truncate(outer);
        for (global, local) in previous {
            self.globals.extend(global);
            frame.locals.extend(local);
        }

        let solution = self.eliminate(at, matrix?)?;
        self.step(at)?;
        for (name, value) in names.iter().zip(solution) {
            self.assign(frame, name, value, at)?;
        }
        Ok(())
    }

    fn equations(
        &mut self,
        at: Token<'_>,
        names: &[String],
        equations: &[(Expr<'_>, Expr<'_>)],
        frame: &Frame,
    ) -> Result<Vec<Vec<Complex64>>> {
        let mut rows = Vec::with_capacity(names.len());
        for (left, right) in equations {
            let lhs = self.affine(at, names, left, frame)?;
            let rhs = self.affine(at, names, right, frame)?;
            let mut row = lhs.subtract_or_add(Token { text: "-", ..at }, &rhs)?;
            row.terms.push(-row.offset);
            rows.push(row.terms);
        }
        Ok(rows)
    }

    fn affine(
        &mut self,
        at: Token<'_>,
        names: &[String],
        expr: &[Operation<'_>],
        frame: &Frame,
    ) -> Result<Affine> {
        let mut stack = Vec::<Affine>::new();
        let size = names.len();
        let missing = || at.error("Missing Sys operand.");
        for op in expr {
            self.step(at)?;
            let value = match *op {
                Operation::Number(x) => Affine::scalar(size, Complex64::from(x)),
                Operation::Name(name) => {
                    if let Some(i) = names.iter().position(|key| name.is(key)) {
                        let mut term = Affine::scalar(size, Complex64::ZERO);
                        term.terms[i] = Complex64::ONE;
                        term
                    } else {
                        Affine::scalar(size, self.value(std::slice::from_ref(op), frame)?)
                    }
                }
                Operation::Negate(token) => stack
                    .pop()
                    .ok_or_else(missing)?
                    .scale(Token { text: "*", ..token }, -Complex64::ONE)?,
                Operation::Binary(token) => {
                    let rhs = stack.pop().ok_or_else(missing)?;
                    let lhs = stack.pop().ok_or_else(missing)?;
                    lhs.combine(token, rhs)?
                }
                Operation::Call(token, arity) => {
                    let start = stack.len().checked_sub(arity).ok_or_else(missing)?;
                    let mut args = Vec::with_capacity(arity);
                    for argument in stack.drain(start..) {
                        if !argument.constant() {
                            return Err(token.error(format!(
                                "Sys requires constant arguments to {}.",
                                token.text
                            )));
                        }
                        args.push(argument.offset);
                    }
                    Affine::scalar(size, self.call(token, &args, frame.depth)?)
                }
                Operation::Calculus(..) => {
                    Affine::scalar(size, self.value(std::slice::from_ref(op), frame)?)
                }
            };
            stack.push(value);
        }
        stack.pop().ok_or_else(missing)
    }

    // Equilibrate rows and columns before pivoting. Node currents, branch
    // voltages and their coefficients can differ by many orders of magnitude.
    fn eliminate(
        &mut self,
        at: Token<'_>,
        mut rows: Vec<Vec<Complex64>>,
    ) -> Result<Vec<Complex64>> {
        let size = rows.len();
        let singular = || at.error("Sys has no unique solution or is too ill-conditioned.");
        let mut scales = vec![0.0_f64; size];
        for row in &mut rows {
            self.step(at)?;
            // A component-wise maximum remains finite for large phasors.
            let scale = row[..size]
                .iter()
                .map(|x| x.re.abs().max(x.im.abs()))
                .fold(0.0, f64::max);
            if scale == 0.0 {
                return Err(singular());
            }
            for value in &mut *row {
                *value = checked(at, *value / scale)?;
            }
            for (scale, x) in scales.iter_mut().zip(row) {
                *scale = scale.max(x.re.abs()).max(x.im.abs());
            }
        }
        if scales.contains(&0.0) {
            return Err(singular());
        }
        for row in &mut rows {
            for (cell, scale) in row.iter_mut().zip(&scales) {
                *cell /= *scale;
            }
        }

        for col in 0..size {
            let pivot = (col..size)
                .max_by(|&a, &b| rows[a][col].norm().total_cmp(&rows[b][col].norm()))
                .ok_or_else(singular)?;
            if rows[pivot][col].norm() <= 64.0 * f64::EPSILON {
                return Err(singular());
            }
            rows.swap(col, pivot);
            let (top, below) = rows.split_at_mut(col + 1);
            let pivot = &top[col];
            for row in below {
                self.step(at)?;
                let factor = complex_binary(Token { text: "/", ..at }, -row[col], pivot[col])?;
                for (cell, value) in row.iter_mut().zip(pivot).skip(col + 1) {
                    *cell = checked(at, multiply_add(factor, *value, *cell))?;
                }
            }
        }

        let mut solution = vec![Complex64::ZERO; size];
        for (i, row) in rows.iter().enumerate().rev() {
            self.step(at)?;
            let mut rhs = row[size];
            for (x, value) in row.iter().zip(&solution).skip(i + 1) {
                rhs = multiply_add(*x, -*value, rhs);
            }
            solution[i] = complex_binary(Token { text: "/", ..at }, rhs, row[i])?;
        }
        for (x, scale) in solution.iter_mut().zip(scales) {
            // Elimination may produce negative zero in either component.
            *x = checked(at, *x / scale)? + Complex64::ZERO;
        }
        Ok(solution)
    }
}

fn multiply_add(a: Complex64, b: Complex64, c: Complex64) -> Complex64 {
    Complex64::new(
        a.re.mul_add(b.re, (-a.im).mul_add(b.im, c.re)),
        a.re.mul_add(b.im, a.im.mul_add(b.re, c.im)),
    )
}
