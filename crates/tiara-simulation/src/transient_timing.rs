use crate::run_results::MAX_TABLE_CELLS;
use crate::simulator::Table;

pub const MAX_TRANSIENT_STEPS: u32 = 1_000_000;

/// Count the hidden steps before the first display point and between the
/// 1,001 samples. Each reporting boundary can split a nonintegral step.
pub fn validate_display_steps(start: f64, interval: f64, ceiling: f64) -> Result<(), String> {
    let increment = interval.min(ceiling);
    let count = |duration: f64| {
        let ratio = duration / increment;
        if !ratio.is_finite() {
            return f64::INFINITY;
        }
        // Avoid counting one extra step for an integral ratio rounded up by an ulp.
        (ratio - time_tolerance(ratio)).ceil()
    };
    if count(interval).mul_add(1000., count(start)) > f64::from(MAX_TRANSIENT_STEPS) {
        return Err("Maximum time step would require more than one million integration steps, including the time before Start display.".into());
    }
    Ok(())
}

pub fn exceeds_step_limit(duration: f64, step: f64) -> bool {
    let limit = f64::from(MAX_TRANSIENT_STEPS);
    duration / step > limit + time_tolerance(limit)
}

pub struct TransientTiming {
    pub output: TransientOutput,
    pub max_step: f64,
}

#[derive(Debug, Default)]
pub struct EdgeSamples {
    pub incoming: std::collections::BTreeMap<u64, Vec<f64>>,
    pub outgoing_zero: Option<Vec<f64>>,
}

pub enum TransientOutput {
    AcceptedSteps { start: f64, stop: f64 },
    FixedGrid(Vec<f64>),
}

impl TransientTiming {
    pub fn new(interval: f64, start: f64, stop: f64, max_step: f64) -> Result<Self, String> {
        if !max_step.is_finite() || max_step <= 0.0 {
            return Err("Transient maximum timestep must be finite and positive.".into());
        }
        if !start.is_finite() || !stop.is_finite() || start < 0.0 || stop <= start {
            return Err("Transient output needs finite, increasing, non-negative times.".into());
        }
        if !interval.is_finite() || interval < 0.0 {
            return Err("Transient output interval must be finite and non-negative.".into());
        }
        let duration = stop - start;
        if exceeds_step_limit(stop, max_step)
            || (interval > 0.0 && duration / interval > f64::from(MAX_TRANSIENT_STEPS))
        {
            return Err(
                "The transient exceeds one million integration steps or output intervals.".into(),
            );
        }
        if interval == 0.0 {
            return Ok(Self {
                output: TransientOutput::AcceptedSteps { start, stop },
                max_step,
            });
        }

        let samples = std::iter::once(start)
            .chain(
                (1..=MAX_TRANSIENT_STEPS)
                    .map(|index| f64::from(index).mul_add(interval, start))
                    .take_while(|at| *at < stop - time_tolerance(stop)),
            )
            .chain(std::iter::once(stop))
            .collect::<Vec<_>>();
        if samples.windows(2).any(|pair| pair[0] >= pair[1]) {
            return Err("The requested transient output times cannot be distinguished.".into());
        }
        Ok(Self {
            output: TransientOutput::FixedGrid(samples),
            max_step,
        })
    }

    pub(crate) fn sample_with_edges(
        &self,
        mut table: Table,
        edges: &EdgeSamples,
    ) -> Result<Table, String> {
        self.validate_external(&table)?;
        let samples = match &self.output {
            TransientOutput::AcceptedSteps { start, stop } => {
                let first = table.rows.first().ok_or_else(invalid_samples)?[0];
                let last = table.rows.last().ok_or_else(invalid_samples)?[0];
                if first != 0.0 || (last - stop).abs() > time_tolerance(*stop) {
                    return Err(invalid_samples());
                }
                table.rows.retain(|row| row[0] >= *start);
                if table.rows.is_empty() {
                    return Err(invalid_samples());
                }
                check_table_size(table.rows.len(), table.columns.len())?;
                return Ok(table);
            }
            TransientOutput::FixedGrid(samples) => samples,
        };
        check_table_size(samples.len(), table.columns.len())?;
        let mut rows = Vec::with_capacity(samples.len());
        let mut source = table.rows.iter().peekable();
        let mut lower = source.next().ok_or_else(invalid_samples)?;
        for &at in samples {
            while source
                .peek()
                .is_some_and(|row| row[0] < at - time_tolerance(at))
            {
                lower = source.next().ok_or_else(invalid_samples)?;
            }
            // Approach a jump using its incoming sample. At the edge and
            // beyond, the ordinary row holds the outgoing value.
            let upper = source.peek().map(|row| {
                if row[0] > at + time_tolerance(at) {
                    edges
                        .incoming
                        .get(&row[0].to_bits())
                        .map_or(row.as_slice(), Vec::as_slice)
                } else {
                    row.as_slice()
                }
            });
            let lower = if lower[0] == 0.0 && at > 0.0 {
                edges.outgoing_zero.as_ref().unwrap_or(lower)
            } else {
                lower
            };
            rows.push(interpolate(lower, upper, at).ok_or_else(invalid_samples)?);
        }
        Ok(Table {
            columns: table.columns,
            rows,
        })
    }

    fn validate_external(&self, table: &Table) -> Result<(), String> {
        if table
            .columns
            .first()
            .is_none_or(|name| !name.eq_ignore_ascii_case("time"))
            || table.rows.len() < 2
            || table.rows.iter().any(|row| {
                row.len() != table.columns.len() || row.iter().any(|value| !value.is_finite())
            })
            || table.rows.windows(2).any(|pair| pair[0][0] >= pair[1][0])
        {
            return Err(invalid_samples());
        }
        if table
            .rows
            .windows(2)
            .any(|pair| pair[1][0] - pair[0][0] > self.max_step + time_tolerance(pair[1][0]))
        {
            return Err("The external transient exceeded the requested maximum timestep.".into());
        }
        Ok(())
    }
}

fn invalid_samples() -> String {
    "The external transient returned invalid or incomplete time samples.".into()
}

fn check_table_size(rows: usize, columns: usize) -> Result<(), String> {
    if rows.saturating_mul(columns) > MAX_TABLE_CELLS {
        return Err("The external transient result exceeds the table size limit.".into());
    }
    Ok(())
}

fn time_tolerance(at: f64) -> f64 {
    8.0 * f64::EPSILON * at.abs()
}

fn interpolate(lower: &[f64], upper: Option<&[f64]>, at: f64) -> Option<Vec<f64>> {
    let tolerance = time_tolerance(at);
    if (lower[0] - at).abs() <= tolerance {
        let mut row = lower.to_vec();
        row[0] = at;
        return Some(row);
    }
    let upper = upper?;
    if (upper[0] - at).abs() <= tolerance {
        let mut row = upper.to_vec();
        row[0] = at;
        return Some(row);
    }
    if at < lower[0] || at > upper[0] {
        return None;
    }
    let fraction = (at - lower[0]) / (upper[0] - lower[0]);
    let row = std::iter::once(at)
        .chain(
            lower[1..]
                .iter()
                .zip(&upper[1..])
                .map(|(low, high)| high.mul_add(fraction, low * (1.0 - fraction))),
        )
        .collect::<Vec<_>>();
    row.iter().all(|value| value.is_finite()).then_some(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_interpolation_keeps_both_limits_at_startup_and_internal_edges() {
        let timing = TransientTiming::new(0.25, 0.0, 1.0, 0.5).unwrap();
        let raw = Table {
            columns: vec!["time".into(), "V(1)".into()],
            rows: vec![vec![0.0, 1.0], vec![0.5, 3.0], vec![1.0, 3.0]],
        };
        let edges = EdgeSamples {
            incoming: [(0.5_f64.to_bits(), vec![0.5, -2.0])].into(),
            outgoing_zero: Some(vec![0.0, -2.0]),
        };
        let result = timing.sample_with_edges(raw, &edges).unwrap();
        assert_eq!(result.column("V(1)").unwrap(), [1.0, -2.0, 3.0, 3.0, 3.0]);
    }

    #[test]
    fn accepted_external_samples_preserve_rows_and_require_full_calculation() {
        let timing = TransientTiming::new(0.0, 0.3, 1.0, 0.5).unwrap();
        let table = |samples: &[f64]| Table {
            columns: vec!["time".into(), "V(1)".into()],
            rows: samples.iter().map(|&at| vec![at, at * at]).collect(),
        };
        let raw = table(&[0.0, 0.2, 0.55, 1.0]);
        let expected = table(&[0.55, 1.0]);
        assert_eq!(
            timing
                .sample_with_edges(raw, &EdgeSamples::default())
                .unwrap(),
            expected
        );
        for invalid in [
            &[0.1, 0.55, 1.0][..],
            &[0.0, 0.2, 0.55, 0.9],
            &[0.0, 0.6, 1.0],
            &[0.0, 0.5, 0.5, 1.0],
        ] {
            assert!(
                timing
                    .sample_with_edges(table(invalid), &EdgeSamples::default())
                    .is_err(),
                "{invalid:?}"
            );
        }
    }
}
