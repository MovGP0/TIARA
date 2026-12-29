//! Delayed arguments for the Interpreter's numerical operators.
use super::{Complex64, Expr, Frame, MAX_CALLS, Result, Runtime, Token, checked, finite, real};

#[cfg(test)]
mod tests;

pub(super) enum Calculus<'a> {
    Derivative(Token<'a>, Expr<'a>),
    Sum(Token<'a>, Expr<'a>),
    Integral(Expr<'a>, Expr<'a>, Expr<'a>, String),
}

// Each component can have a very different magnitude and cancellation history.
#[derive(Default)]
struct Accumulator {
    sum: f64,
    correction: f64,
}

impl Accumulator {
    const fn add(&mut self, term: f64) {
        let next = self.sum + term;
        self.correction += if self.sum.abs() >= term.abs() {
            (self.sum - next) + term
        } else {
            (term - next) + self.sum
        };
        self.sum = next;
    }

    const fn total(&self) -> f64 {
        self.sum + self.correction
    }
}

impl Runtime<'_> {
    pub(super) fn calculus(
        &mut self,
        at: Token<'_>,
        request: &Calculus<'_>,
        frame: &Frame,
    ) -> Result<Complex64> {
        if self.sampling >= MAX_CALLS {
            return Err(at.error("Interpreter sampling depth exceeded."));
        }
        self.sampling += 1;
        let value = self.sample_expression(at, request, frame);
        self.sampling -= 1;
        value
    }

    fn sample_expression(
        &mut self,
        at: Token<'_>,
        request: &Calculus<'_>,
        frame: &Frame,
    ) -> Result<Complex64> {
        match request {
            Calculus::Derivative(function, point) => {
                let x = real(at, self.value(point, frame)?)?;
                self.differentiate(at, *function, x, frame.depth)
            }
            Calculus::Sum(function, point) => {
                let end = real(at, self.value(point, frame)?)?;
                self.integrate(at, 0.0, end, |runtime, x| {
                    runtime.call(*function, &[x.into()], frame.depth)
                })
            }
            Calculus::Integral(expr, left, right, variable) => {
                // Evaluate the bounds in the enclosing scope before shadowing
                // the variable. Integ(t, 0, t, t) uses the caller's upper t.
                let start = real(at, self.value(left, frame)?)?;
                let end = real(at, self.value(right, frame)?)?;
                let mut scope = frame.clone();
                scope.locals.insert(variable.clone(), start.into());
                self.integrate(at, start, end, |runtime, x| {
                    let slot = scope
                        .locals
                        .get_mut(variable)
                        .ok_or_else(|| at.error("Missing integration variable."))?;
                    *slot = x.into();
                    runtime.value(expr, &scope)
                })
            }
        }
    }

    // 0x017e8dc0 uses an absolute, symmetric difference.
    fn differentiate(
        &mut self,
        at: Token<'_>,
        function: Token<'_>,
        x: f64,
        depth: usize,
    ) -> Result<Complex64> {
        let h = self.options.differentiation_step;
        if !h.is_finite() || h <= 0.0 {
            return Err(at.error("Differentiation requires a positive finite step."));
        }
        let right = finite(at, x + h)?;
        let left = finite(at, x - h)?;
        if left >= x || right <= x {
            return Err(at.error("Differentiation step is too small at this point."));
        }
        self.step(at)?;
        let high = self.call(function, &[right.into()], depth)?;
        self.step(at)?;
        let low = self.call(function, &[left.into()], depth)?;
        let slope = |upper: f64, lower: f64| {
            let delta = upper - lower;
            if delta.is_finite() && (2.0 * h).is_finite() {
                delta / (2.0 * h)
            } else {
                lower.mul_add(-0.5, upper * 0.5) / h
            }
        };
        checked(
            at,
            Complex64::new(slope(high.re, low.re), slope(high.im, low.im)),
        )
    }

    // 0x017e8f40 and 0x017e90f0 use composite Simpson weights. Round
    // odd counts up before computing the spacing to preserve both endpoints.
    fn integrate(
        &mut self,
        at: Token<'_>,
        start: f64,
        end: f64,
        mut sample: impl FnMut(&mut Self, f64) -> Result<Complex64>,
    ) -> Result<Complex64> {
        let requested = self.options.integration_subdivisions;
        if requested == 0 {
            return Err(at.error("Integration requires a positive subdivision count."));
        }
        let count = requested
            .checked_add(requested % 2)
            .ok_or_else(|| at.error("Integration subdivision count is too large."))?;
        if count as usize >= self.steps {
            return Err(at.error("Integration would exceed the Interpreter step limit."));
        }
        let span = finite(at, end - start)?;
        let step = span / f64::from(count);
        if span != 0.0 && ((start + step) - start == 0.0 || (end - step) - end == 0.0) {
            return Err(at.error("Integration step is too small for these bounds."));
        }

        // Compensate cancellation across positive and negative lobes. Scaling
        // the weights first avoids overflow for large, bounded integrands.
        let scale = 3.0 * f64::from(count);
        let mut re = Accumulator::default();
        let mut im = Accumulator::default();
        for i in 0..=count {
            self.step(at)?;
            let (x, weight) = if i == count {
                (end, 1.0)
            } else if i == 0 {
                (start, 1.0)
            } else {
                // Form the fraction first so a symmetric interval samples
                // zero exactly, including when that point is singular.
                let fraction = f64::from(i) / f64::from(count);
                (
                    span.mul_add(fraction, start),
                    if i.is_multiple_of(2) { 2.0 } else { 4.0 },
                )
            };
            let term = sample(self, x)? * (weight / scale);
            re.add(term.re);
            im.add(term.im);
        }
        checked(at, Complex64::new(re.total() * span, im.total() * span))
    }
}
