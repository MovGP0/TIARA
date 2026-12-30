//! Threshold partial pivoting for the active coefficient matrix.
use crate::{Circuit, Error};

/// Optional SPICE pivot limits. By default the largest magnitude in the
/// active column wins and only a zero column is singular.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Pivoting {
    relative: Option<f64>,
    absolute: Option<f64>,
}

impl Circuit<'_> {
    /// Apply the same policy to DC, complex AC, noise and transient solves.
    #[must_use]
    pub const fn with_pivoting(mut self, pivoting: Pivoting) -> Self {
        self.pivoting = pivoting;
        self
    }
}

impl Pivoting {
    /// Set PIVREL and PIVTOL independently.
    ///
    /// # Errors
    /// PIVREL must be in (0, 1]. PIVTOL must be positive and finite.
    pub fn new(relative: Option<f64>, absolute: Option<f64>) -> Result<Self, Error> {
        if relative.is_some_and(|v| !(v > 0. && v <= 1.)) {
            return Err(Error::InvalidValue("PIVREL".into()));
        }
        if absolute.is_some_and(|v| !v.is_finite() || v <= 0.) {
            return Err(Error::InvalidValue("PIVTOL".into()));
        }
        Ok(Self { relative, absolute })
    }

    /// Select a row in the remaining square block. The callback gives the
    /// magnitude at zero-based (row, column), excluding the right-hand side.
    /// The absolute threshold is in unscaled matrix units. With explicit
    /// PIVREL, rank eligible rows by pivot magnitude / largest row magnitude.
    /// Ties favor the larger pivot, then the earliest row.
    ///
    /// # Errors
    /// Rejects zero columns, invalid magnitudes and columns below PIVTOL.
    pub fn select(
        self,
        name: &str,
        size: usize,
        magnitude: impl Fn(usize, usize) -> f64,
    ) -> Result<usize, Error> {
        self.select_rows(
            name,
            0..size,
            |i| magnitude(i, 0),
            |i| {
                let mut largest = 0_f64;
                for j in 1..size {
                    let value = magnitude(i, j);
                    if !value.is_finite() || value < 0. {
                        return Err(Error::NonFinite);
                    }
                    largest = largest.max(value);
                }
                Ok(largest)
            },
        )
    }

    // The sparse solver visits only rows with a nonzero in the pivot column.
    // Keep both the eligibility thresholds and the scaling rule identical.
    pub(crate) fn select_rows(
        self,
        name: &str,
        rows: impl Iterator<Item = usize> + Clone,
        magnitude: impl Fn(usize) -> f64,
        row_scale: impl Fn(usize) -> Result<f64, Error>,
    ) -> Result<usize, Error> {
        let mut best = 0;
        let mut largest = 0.;
        for i in rows.clone() {
            let value = magnitude(i);
            if !value.is_finite() || value < 0. {
                return Err(Error::NonFinite);
            }
            if value > largest {
                largest = value;
                best = i;
            }
        }
        if largest == 0. {
            return Err(Error::Singular(name.into()));
        }
        let absolute = self.absolute.unwrap_or(0.);
        if largest < absolute {
            return Err(Error::Pivot(format!(
                "column {name} (maximum {largest:e}, minimum {absolute:e})"
            )));
        }
        let Some(relative) = self.relative else {
            return Ok(best);
        };
        let minimum = absolute.max(relative * largest);
        let mut rank = (0., 0.);
        for i in rows {
            let pivot = magnitude(i);
            if pivot == 0. || pivot < minimum {
                continue;
            }
            let scale = pivot.max(row_scale(i)?);
            let candidate = (pivot / scale, pivot);
            if candidate > rank {
                best = i;
                rank = candidate;
            }
        }
        Ok(best)
    }
}
