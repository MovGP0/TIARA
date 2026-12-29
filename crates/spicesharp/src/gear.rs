//! Variable-step backward differentiation formulas for charge and flux.
use crate::Error;

/// Maximum number of intervals preceding the current step (Gear orders 1–6).
pub const GEAR_HISTORY: usize = 5;

/// Derivative at the new point is (new value − held value) / interval.
/// Only accepted points may enter the history.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GearStep {
    interval: f64,
    order: usize,
    weights: [f64; GEAR_HISTORY],
}

impl GearStep {
    /// Select an order up to `requested` using actual interval lengths
    /// in seconds, newest first. Pad missing intervals with trailing zeros.
    ///
    /// # Errors
    /// Rejects orders outside 1–6, invalid step lengths, gaps in history
    /// and unrepresentable coefficients.
    pub fn new(
        elapsed: f64,
        intervals: &[f64; GEAR_HISTORY],
        requested: u8,
    ) -> Result<Self, Error> {
        // Use the classical bound for BDF2 and Skelboe's practical swing limits
        // for higher orders. Any shorter stencil must include the newest step.
        // This lets the order fall temporarily on recovery from a short corner step.
        const MAX_GROWTH: [f64; GEAR_HISTORY] =
            [1.0 + std::f64::consts::SQRT_2, 1.9, 1.5, 1.2, 1.05];
        if !(1..=6).contains(&requested) {
            return Err(Error::InvalidValue("Gear order (1–6)".into()));
        }
        if !elapsed.is_finite()
            || elapsed <= 0.0
            || intervals.iter().any(|&h| !h.is_finite() || h < 0.0)
            || intervals.windows(2).any(|p| p[0] == 0.0 && p[1] > 0.0)
        {
            return Err(Error::InvalidValue("Gear time intervals".into()));
        }
        let mut ages = [1.0; GEAR_HISTORY + 1];
        let mut order = 1;
        let mut growth = 1.0_f64;
        let mut newer = elapsed;
        for (&older, limit) in intervals
            .iter()
            .zip(MAX_GROWTH)
            .take(usize::from(requested) - 1)
        {
            if older == 0.0 {
                break;
            }
            growth = growth.max(newer / older);
            let age = ages[order - 1] + older / elapsed;
            if growth > limit || !age.is_finite() {
                break;
            }
            ages[order] = age;
            order += 1;
            newer = older;
        }
        let ages = &ages[..order];
        // Differentiate the Lagrange interpolant at the new point (age zero).
        // The ages are in units of the current time step.
        let leading: f64 = ages.iter().map(|age| age.recip()).sum();
        let mut weights = [0.0; GEAR_HISTORY];
        for (index, &age) in ages.iter().enumerate().skip(1) {
            let weight = ages
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != index)
                .fold(-age.recip() / leading, |value, (_, &other)| {
                    value * (other / (other - age))
                });
            if !weight.is_finite() {
                return Err(Error::NonFinite);
            }
            weights[index - 1] = weight;
        }
        let interval = elapsed / leading;
        if interval == 0.0 {
            return Err(Error::NonFinite);
        }
        Ok(Self {
            interval,
            order,
            weights,
        })
    }

    /// Effective time interval for the companion model, in seconds.
    #[must_use]
    pub const fn interval(self) -> f64 {
        self.interval
    }

    /// Actual order after startup, growth and history limits.
    #[must_use]
    pub const fn order(self) -> usize {
        self.order
    }

    /// Combine the most recent accepted value and its predecessors, newest
    /// first. Differences preserve a constant history exactly.
    #[must_use]
    pub fn held(self, latest: f64, earlier: &[f64; GEAR_HISTORY]) -> f64 {
        self.weights
            .iter()
            .zip(earlier)
            .take(self.order - 1)
            .fold(latest, |carry, (&weight, &older)| {
                weight.mul_add(latest - older, carry)
            })
    }
}
