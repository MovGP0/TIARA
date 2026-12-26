//! Frequency-dependent limits on the displayed rectangular responses.

use super::{Analyzer, Format, Point, Trace};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Axis {
    Magnitude,
    Phase,
    Unwrapped,
    Delay,
    Swr,
}

impl Axis {
    const fn displayed(self, format: Format) -> bool {
        matches!(
            (self, format),
            (Self::Magnitude, Format::Magnitude | Format::Bode)
                | (Self::Phase, Format::Phase | Format::Bode)
                | (Self::Unwrapped, Format::Unwrapped)
                | (Self::Delay, Format::Delay)
                | (Self::Swr, Format::Swr)
        )
    }

    fn response(self, point: &Point) -> Option<f64> {
        match self {
            Self::Magnitude => point.db,
            Self::Phase => point.phase_degrees,
            Self::Unwrapped => point.unwrapped_degrees,
            Self::Delay => point.delay_seconds,
            Self::Swr => point.matching?.swr,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Off,
    Upper,
    Lower,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Segment {
    pub axis: Axis,
    pub kind: Kind,
    pub start_hz: f64,
    pub stop_hz: f64,
    pub start: f64,
    pub stop: f64,
}

impl Segment {
    fn validate(self) -> Result<(), String> {
        if !(0. < self.start_hz && self.start_hz < self.stop_hz && self.stop_hz <= 4.5e9) {
            return Err(
                "Limit frequencies must increase from above zero to at most 4.5 GHz.".into(),
            );
        }
        for value in [self.start, self.stop] {
            if !value.is_finite() || !(self.stop - self.start).is_finite() {
                return Err("Limit values are outside the supported numeric range.".into());
            }
            match self.axis {
                Axis::Swr if value < 1. => return Err("SWR limits must be at least one.".into()),
                Axis::Phase if !(-180.0..=180.0).contains(&value) => {
                    return Err("Phase limits must be between −180° and 180°.".into());
                }
                _ => {}
            }
        }
        Ok(())
    }

    // Interpolate in hertz even on a logarithmic display. Use the exact
    // authored endpoint values to avoid rejecting a point on the boundary.
    fn violates(self, hz: f64, value: f64) -> bool {
        let bound = if hz >= self.stop_hz {
            self.stop
        } else {
            let fraction = (hz - self.start_hz) / (self.stop_hz - self.start_hz);
            (self.stop - self.start).mul_add(fraction, self.start)
        };
        match self.kind {
            Kind::Off => false,
            Kind::Upper => value > bound,
            Kind::Lower => value < bound,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Limits {
    pub enabled: bool,
    pub visible: bool,
    pub segments: Vec<Segment>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Off,
    Pending,
    Pass,
    Fail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Violation {
    pub axis: Axis,
    pub index: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LimitStatus {
    pub config: Limits,
    pub status: Outcome,
    pub checked: usize,
    pub violations: Vec<Violation>,
}

impl Limits {
    pub(super) const fn transition(&mut self, format: Format) {
        if matches!(format, Format::Smith | Format::Polar) {
            self.enabled = false;
            self.visible = false;
        }
    }

    fn validate(&self, format: Format) -> Result<(), String> {
        if self.segments.len() > 64 {
            return Err("Use at most 64 network limits.".into());
        }
        for segment in &self.segments {
            segment.validate()?;
        }
        if self.enabled || self.visible {
            if matches!(format, Format::Smith | Format::Polar) {
                return Err("Limit testing requires a rectangular response.".into());
            }
            if !self
                .segments
                .iter()
                .any(|s| s.kind != Kind::Off && s.axis.displayed(format))
            {
                return Err("Add an upper or lower limit for this response.".into());
            }
        }
        Ok(())
    }

    fn evaluate(&self, format: Format, trace: Option<&Trace>) -> LimitStatus {
        let mut result = LimitStatus {
            config: self.clone(),
            status: if self.enabled {
                Outcome::Pending
            } else {
                Outcome::Off
            },
            checked: 0,
            violations: Vec::new(),
        };
        let Some(trace) = trace.filter(|_| self.enabled) else {
            return result;
        };
        // A sample may be bounded on both sides. Count it once per axis,
        // and never invent a value across a gap in a segmented sweep.
        let mut checked = BTreeSet::new();
        let mut failed = BTreeSet::new();
        let mut incomplete = false;
        for segment in &self.segments {
            if segment.kind == Kind::Off || !segment.axis.displayed(format) {
                continue;
            }
            let mut covered = false;
            for (index, point) in trace.points.iter().enumerate() {
                if !(segment.start_hz..=segment.stop_hz).contains(&point.frequency_hz) {
                    continue;
                }
                let Some(value) = segment.axis.response(point).filter(|v| v.is_finite()) else {
                    incomplete = true;
                    continue;
                };
                covered = true;
                let sample = Violation {
                    axis: segment.axis,
                    index,
                };
                checked.insert(sample);
                if segment.violates(point.frequency_hz, value) {
                    failed.insert(sample);
                }
            }
            incomplete |= !covered;
        }
        result.checked = checked.len();
        result.violations = failed.into_iter().collect();
        if !result.violations.is_empty() {
            result.status = Outcome::Fail;
        } else if result.checked > 0 && !incomplete {
            result.status = Outcome::Pass;
        }
        result
    }
}

impl Analyzer {
    /// Replace the table without acquiring or changing any measured samples.
    ///
    /// # Errors
    /// Rejects invalid values, an incompatible display or a missing active bound.
    pub fn set_limits(&mut self, limits: Limits) -> Result<(), String> {
        limits.validate(self.settings.format)?;
        self.limits = limits;
        Ok(())
    }

    /// Evaluate the current displayed response, including active trace math.
    #[must_use]
    pub fn limit_status(&self) -> LimitStatus {
        self.limits.evaluate(self.settings.format, self.trace())
    }
}

#[cfg(test)]
mod tests;
