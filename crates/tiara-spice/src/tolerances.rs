//! Nonlinear convergence checks for a single circuit.
use crate::{Circuit, Error};

/// Optional overrides for the Newton voltage step and terminal current error.
/// Unspecified limits keep their individual defaults. These have no effect on
/// local truncation error or the time grid.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tolerances {
    /// RELTOL, a fraction. Defaults to 1e-10 for voltage and 1e-9 for current.
    pub relative: Option<f64>,
    /// VNTOL in volts. Defaults to 1e-12.
    pub voltage: Option<f64>,
    /// ABSTOL in amperes. Defaults to 1e-13.
    pub current: Option<f64>,
}

impl Circuit<'_> {
    /// Limit Newton matrix solves for each fixed switch configuration.
    /// The first trial counts, including when it converges. The default is 150.
    /// Linear solves and the number of switch configurations tried are unchanged.
    #[must_use]
    pub const fn with_iteration_limit(mut self, limit: std::num::NonZeroU32) -> Self {
        self.iteration_limit = limit.get();
        self
    }

    /// Set the convergence limits for all nonlinear solves on this circuit.
    ///
    /// # Errors
    /// All overrides must be positive and finite. RELTOL must be below one.
    pub fn with_tolerances(mut self, tolerances: Tolerances) -> Result<Self, Error> {
        for (name, value) in [
            ("RELTOL", tolerances.relative),
            ("VNTOL", tolerances.voltage),
            ("ABSTOL", tolerances.current),
        ] {
            if value.is_some_and(|v| !v.is_finite() || v <= 0.) {
                return Err(Error::InvalidValue(name.into()));
            }
        }
        if tolerances.relative.is_some_and(|r| r >= 1.) {
            return Err(Error::InvalidValue("RELTOL".into()));
        }
        self.tolerances = tolerances;
        Ok(self)
    }
}

fn within(a: f64, b: f64, reference: f64, relative: f64, absolute: f64) -> bool {
    if !a.is_finite() || !b.is_finite() {
        return false;
    }
    let limit = relative.mul_add(reference, absolute);
    let delta = (a - b).abs();
    if delta.is_infinite() && limit.is_infinite() {
        // Both mathematical quantities can exceed MAX with finite operands.
        // Compare half of each instead of accepting infinity <= infinity.
        return 0.5_f64.mul_add(a, -0.5 * b).abs()
            <= relative.mul_add(0.5 * reference, 0.5 * absolute);
    }
    delta <= limit
}

impl Tolerances {
    pub(crate) fn voltage_ok(&self, previous: f64, next: f64) -> bool {
        within(
            next,
            previous,
            next.abs(),
            self.relative.unwrap_or(1e-10),
            self.voltage.unwrap_or(1e-12),
        )
    }

    pub(crate) fn current_ok(&self, actual: f64, estimated: f64) -> bool {
        within(
            actual,
            estimated,
            actual.abs().max(estimated.abs()),
            self.relative.unwrap_or(1e-9),
            self.current.unwrap_or(1e-13),
        )
    }
}

#[cfg(test)]
mod tests;
