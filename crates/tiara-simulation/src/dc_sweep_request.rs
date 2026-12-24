//! Logical DC transfer requests. Only ordinary linear ranges become SPICE directives.

use crate::simulator::Table;
use crate::spice_netlist::{Analysis, DcSweepRange, Netlist};

/// A logarithmic nested range with a total point count, including both bounds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogarithmicRange {
    pub source: String,
    pub from: String,
    pub to: String,
    pub points: usize,
}

impl LogarithmicRange {
    fn values(&self) -> Result<Vec<f64>, String> {
        let read = |text: &str| {
            crate::expression::evaluate(text)
                .map_err(|_| format!("{} has an invalid logarithmic range: {text}", self.source))
        };
        logarithmic_values(read(&self.from)?, read(&self.to)?, self.points)
    }
}

/// How the nested source values are spaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NestedSweep {
    Linear(DcSweepRange),
    Logarithmic(LogarithmicRange),
}

impl NestedSweep {
    fn source(&self) -> &str {
        match self {
            Self::Linear(range) => &range.source,
            Self::Logarithmic(range) => &range.source,
        }
    }

    fn values(&self) -> Result<Vec<f64>, String> {
        match self {
            Self::Linear(range) => super::values(range),
            Self::Logarithmic(range) => range.values(),
        }
    }
}

/// One linear main sweep, optionally repeated for a second source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub main: DcSweepRange,
    pub nested: Option<NestedSweep>,
}

impl Request {
    /// The ordinary directive, when both ranges are linear.
    #[must_use]
    pub fn linear_analysis(&self) -> Option<Analysis> {
        match &self.nested {
            None => Some(self.main.analysis()),
            Some(NestedSweep::Linear(nested)) => Some(Analysis::DcNested {
                main: self.main.clone(),
                nested: nested.clone(),
            }),
            Some(NestedSweep::Logarithmic(_)) => None,
        }
    }

    /// Check numerical ranges, representable progress and the combined case limit.
    /// # Errors
    /// Returns a named error for an invalid or excessive request.
    pub fn validate(&self) -> Result<(), String> {
        let horizontal = super::values(&self.main)?;
        if let Some(nested) = &self.nested {
            if self.main.source.eq_ignore_ascii_case(nested.source()) {
                return Err(if self.main.source.starts_with(['R', 'r']) {
                    "Main sweep and Nested sweep must use different resistors".to_owned()
                } else {
                    "Main sweep and Nested sweep must use different sources".to_owned()
                });
            }
            let outer = nested.values()?;
            if horizontal
                .len()
                .checked_mul(outer.len())
                .is_none_or(|cases| cases > super::MAX_CASES)
            {
                return Err(format!(
                    "The combined sweep must not exceed {} cases",
                    super::MAX_CASES
                ));
            }
        }
        Ok(())
    }

    pub(crate) fn source_grid(&self) -> Result<super::SourceGrid, String> {
        self.validate()?;
        Ok(super::SourceGrid {
            main: super::SourceAxis {
                name: self.main.source.clone(),
                values: super::values(&self.main)?,
            },
            nested: self
                .nested
                .as_ref()
                .map(|axis| -> Result<_, String> {
                    Ok(super::SourceAxis {
                        name: axis.source().into(),
                        values: axis.values()?,
                    })
                })
                .transpose()?,
        })
    }

    /// Run ordinary main requests through the supplied solver and combine complete families.
    /// # Errors
    /// Refuses invalid ranges, sources, failed solves or malformed result tables.
    /// No partial result is returned.
    pub fn run(
        &self,
        netlist: &Netlist,
        mut solve: impl FnMut(&Netlist) -> Result<Table, String>,
    ) -> Result<Table, String> {
        self.validate()?;
        super::source_line(netlist, &self.main.source)?;
        if let Some(nested) = &self.nested {
            return super::run_nested_values(
                netlist,
                &self.main,
                nested.source(),
                &nested.values()?,
                solve,
            );
        }
        let mut request = netlist.clone();
        request.asking = Some(self.main.analysis());
        let table = solve(&request)?;
        super::validate_family(&table, &super::values(&self.main)?, &self.main.source, None)?;
        if table
            .rows
            .len()
            .checked_mul(table.columns.len())
            .is_none_or(|cells| cells > super::MAX_RESULT_CELLS)
        {
            return Err("DC result exceeds the table size limit".to_owned());
        }
        Ok(table)
    }
}

/// Calculate the nested logarithmic samples from the independent transfer specification.
/// # Errors
/// Refuses non-positive, decreasing, excessive or unrepresentable ranges and counts.
pub fn logarithmic_values(from: f64, to: f64, points: usize) -> Result<Vec<f64>, String> {
    if !from.is_finite() || !to.is_finite() || from <= 0.0 || to <= from || to > 1e50 {
        return Err(
            "Nested sweep: logarithmic bounds must be positive, increasing and at most 1e50"
                .to_owned(),
        );
    }
    if !(2..=super::MAX_CASES).contains(&points) {
        return Err(format!(
            "Nested logarithmic sweep needs 2 through {} points",
            super::MAX_CASES
        ));
    }
    logarithmic_grid(from, to, points)
}

pub(super) fn logarithmic_grid(from: f64, to: f64, points: usize) -> Result<Vec<f64>, String> {
    if points == 1 {
        return Ok(vec![from]);
    }
    let intervals = u32::try_from(points - 1).map_err(|_| "Too many nested logarithmic points")?;
    let ratio = to / from;
    let mut values = Vec::with_capacity(points);
    for index in 0..=intervals {
        let fraction = f64::from(index) / f64::from(intervals);
        let value = if index == 0 {
            from
        } else if index == intervals {
            to
        } else if ratio.is_finite() {
            from * ratio.powf(fraction)
        } else {
            (to.ln() - from.ln()).mul_add(fraction, from.ln()).exp()
        };
        if !value.is_finite()
            || value <= 0.0
            || value > to
            || values.last().is_some_and(|previous| value <= *previous)
        {
            return Err("Nested logarithmic samples cannot be represented distinctly".to_owned());
        }
        values.push(value);
    }
    Ok(values)
}
