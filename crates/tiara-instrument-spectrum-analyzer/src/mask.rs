//! Pass/fail masks use absolute frequency and the displayed amplitude unit.
//! Between vertices interpolate in dB. Outside them hold the nearest endpoint.
use super::{Analyzer, Trace};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Boundary {
    pub enabled: bool,
    pub points: Vec<[f64; 2]>,
}

impl Boundary {
    fn validate(&self) -> Result<(), String> {
        if (self.enabled && self.points.is_empty()) || self.points.len() > 200 {
            return Err("Supply 1 to 200 points for each enabled limit".into());
        }
        if self
            .points
            .iter()
            .any(|[x, y]| !(0.0..=1.5e9).contains(x) || !y.is_finite())
            || self.points.windows(2).any(|p| p[0][0] >= p[1][0])
        {
            return Err("Use increasing frequencies from 0 to 1.5 GHz and finite limits".into());
        }
        Ok(())
    }

    fn at(&self, hz: f64) -> Option<f64> {
        if !self.enabled {
            return None;
        }
        let split = self.points.partition_point(|p| p[0] < hz);
        let [left, a] = *self.points.get(split.saturating_sub(1))?;
        let Some(&[right, b]) = self.points.get(split) else {
            return Some(a);
        };
        if split == 0 {
            return Some(a);
        }
        let t = (hz - left) / (right - left);
        Some(a.mul_add(1.0 - t, b * t))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mask {
    pub upper: Boundary,
    pub lower: Boundary,
}

impl Mask {
    fn validate(&self) -> Result<(), String> {
        self.upper.validate()?;
        self.lower.validate()?;
        for &[x, _] in self.upper.points.iter().chain(&self.lower.points) {
            if self
                .upper
                .at(x)
                .zip(self.lower.at(x))
                .is_some_and(|(hi, lo)| hi < lo)
            {
                return Err("Lower limit exceeds upper limit".into());
            }
        }
        Ok(())
    }

    fn violation(&self, trace: &Trace) -> Option<String> {
        for bin in &trace.bins {
            let hz = bin.frequency_hz;
            let Some(value) = bin.dbm.filter(|v| v.is_finite()) else {
                return Some(format!("No finite reading at {hz} Hz"));
            };
            if self.upper.at(hz).is_some_and(|limit| value > limit) {
                return Some(format!("Above upper limit at {hz} Hz"));
            }
            if self.lower.at(hz).is_some_and(|limit| value < limit) {
                return Some(format!("Below lower limit at {hz} Hz"));
            }
        }
        None
    }
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Statistics {
    pub sweeps: u32,
    pub passed: u32,
    pub failure: Option<String>,
}

impl Analyzer {
    /// # Errors
    /// Invalid or conflicting boundaries leave the active test unchanged.
    pub fn set_mask(&mut self, mask: Mask) -> Result<(), String> {
        mask.validate()?;
        if mask != self.mask {
            self.mask = mask;
            self.clear_statistics();
        }
        Ok(())
    }

    #[must_use]
    pub const fn mask(&self) -> &Mask {
        &self.mask
    }

    #[must_use]
    pub const fn statistics(&self) -> &Statistics {
        &self.statistics
    }

    pub fn clear_statistics(&mut self) {
        self.statistics = Statistics::default();
    }

    pub(super) fn evaluate_mask(&mut self) {
        if !self.mask.upper.enabled && !self.mask.lower.enabled {
            return;
        }
        let failure = if self.normalizing() {
            match self.normalized_trace() {
                Ok(trace) => self.mask.violation(&trace),
                Err(message) => Some(message),
            }
        } else if let Some(trace) = self.trace() {
            self.mask.violation(trace)
        } else {
            return;
        };
        let stats = &mut self.statistics;
        stats.sweeps = stats.sweeps.saturating_add(1);
        if failure.is_none() {
            stats.passed = stats.passed.saturating_add(1);
        }
        stats.failure = failure;
    }
}
