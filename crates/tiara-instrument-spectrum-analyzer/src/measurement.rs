//! Channel and occupied bandwidth measurements on the latest complete FFT.
//! Keep the linear input power independent of the video filter and display detector.

use super::{Analyzer, SAMPLES, Settings};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Measure {
    Off,
    Channel {
        width_hz: f64,
    },
    Adjacent {
        width_hz: f64,
        adjacent_hz: f64,
        spacing_hz: f64,
    },
    Occupied {
        percent: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Measurement {
    Channel {
        power_dbm: Option<f64>,
        density_dbm_hz: Option<f64>,
    },
    Adjacent {
        power_dbm: Option<f64>,
        lower_dbm: Option<f64>,
        upper_dbm: Option<f64>,
        lower_dbc: Option<f64>,
        upper_dbc: Option<f64>,
    },
    Occupied {
        lower_hz: f64,
        upper_hz: f64,
        width_hz: f64,
        error_hz: f64,
    },
    Unresolved {
        reason: &'static str,
    },
}

impl Measure {
    pub(super) fn validate(self, settings: Settings) -> Result<(), String> {
        if self == Self::Off {
            return Ok(());
        }
        if settings.tracking {
            return Err("Turn off tracking for FFT power measurements".into());
        }
        let span = settings.stop_hz - settings.start_hz;
        #[allow(clippy::cast_precision_loss)] // Interval is at most 10^9 ps.
        let resolution = 1e12 / (settings.sample_interval_ps() as f64 * f64::from(SAMPLES));
        if span < 100.0 || span < 2.0 * resolution {
            return Err("Increase span or decrease RBW to resolve the measurement".into());
        }
        match self {
            Self::Channel { width_hz } => {
                let min = resolution.max(100.0).max(span / 20.0);
                if !(min..=span).contains(&width_hz) {
                    return Err(format!("Integration width must be {min} to {span} Hz"));
                }
            }
            Self::Adjacent {
                width_hz,
                adjacent_hz,
                spacing_hz,
            } => {
                let min = resolution.max(33.0);
                if !(min..=span).contains(&width_hz)
                    || !(min.max(width_hz / 20.0)..=width_hz * 20.0).contains(&adjacent_hz)
                {
                    return Err("Resolve each channel with at least one FFT bin and use adjacent widths from 1/20 to 20 times the main width".into());
                }
                if !(f64::midpoint(width_hz, adjacent_hz)..=(span - adjacent_hz) / 2.0)
                    .contains(&spacing_hz)
                {
                    return Err(
                        "Adjust spacing to fit three non-overlapping channels inside the span"
                            .into(),
                    );
                }
            }
            Self::Occupied { percent } if !(1.0..=99.99).contains(&percent) => {
                return Err("Occupied power must be 1 to 99.99 percent".into());
            }
            _ => {}
        }
        Ok(())
    }
}

impl Analyzer {
    #[must_use]
    pub const fn measure(&self) -> Measure {
        self.measure
    }

    /// Select a measurement without resampling or changing the trace.
    /// # Errors
    /// Rejects unresolvable widths, invalid placement or a tracking sweep.
    pub fn set_measure(&mut self, request: Measure) -> Result<(), String> {
        request.validate(self.settings)?;
        self.measure = request;
        Ok(())
    }

    /// No reading is available when off or before a complete acquisition.
    #[must_use]
    pub fn measurement(&self) -> Option<Measurement> {
        let power = self.power.as_ref()?;
        let center = f64::midpoint(self.settings.start_hz, self.settings.stop_hz);
        let level = |hz, width| power.channel(hz, width, self.settings.stop_hz);
        Some(match self.measure {
            Measure::Off => return None,
            Measure::Channel { width_hz } => {
                let power_dbm = level(center, width_hz);
                Measurement::Channel {
                    power_dbm,
                    density_dbm_hz: power_dbm.map(|dbm| (-10.0_f64).mul_add(width_hz.log10(), dbm)),
                }
            }
            Measure::Adjacent {
                width_hz,
                adjacent_hz,
                spacing_hz,
            } => {
                let power_dbm = level(center, width_hz);
                let lower_dbm = level(center - spacing_hz, adjacent_hz);
                let upper_dbm = level(center + spacing_hz, adjacent_hz);
                Measurement::Adjacent {
                    power_dbm,
                    lower_dbm,
                    upper_dbm,
                    lower_dbc: lower_dbm.zip(power_dbm).map(|(side, main)| side - main),
                    upper_dbc: upper_dbm.zip(power_dbm).map(|(side, main)| side - main),
                }
            }
            Measure::Occupied { percent } => power.occupied(center, percent),
        })
    }
}

#[derive(Debug, Clone)]
pub struct PowerSpectrum {
    bins: Vec<(f64, f64)>,
    peak_dbm: Option<f64>,
}

impl PowerSpectrum {
    pub(super) fn new(points: &[(f64, f64)], ohms: f64) -> Self {
        // The common reference prevents overflow when squaring a large RMS voltage.
        let peak = points.iter().map(|p| p.1).fold(0.0, f64::max);
        let peak_dbm = (peak > 0.0).then(|| {
            let calibration = (-10.0_f64).mul_add(ohms.log10(), 30.0);
            20.0_f64.mul_add(peak.log10(), calibration)
        });
        let bins = points
            .iter()
            .map(|&(hz, rms)| {
                let relative = if peak > 0.0 { rms / peak } else { 0.0 };
                (hz, relative * relative)
            })
            .collect();
        Self { bins, peak_dbm }
    }

    fn channel(&self, center: f64, width: f64, stop: f64) -> Option<f64> {
        let peak = self.peak_dbm?;
        let low = center - width / 2.0;
        let high = center + width / 2.0;
        // A shared edge belongs only to the channel on its right.
        let sum: f64 = self
            .bins
            .iter()
            .filter(|&&(hz, _)| hz >= low && (hz < high || (hz >= stop && high >= stop)))
            .map(|&(_, power)| power)
            .sum();
        (sum > 0.0).then(|| 10.0_f64.mul_add(sum.log10(), peak))
    }

    fn occupied(&self, center: f64, percent: f64) -> Measurement {
        let total: f64 = self.bins.iter().map(|p| p.1).sum();
        if total <= 0.0 {
            return Measurement::Unresolved {
                reason: "No power in the selected span",
            };
        }
        let tail = total * ((100.0 - percent) / 200.0);
        let mut lower_sum = 0.0;
        let mut upper_sum = 0.0;
        let lower = self.bins.iter().find(|p| {
            lower_sum += p.1;
            lower_sum > tail
        });
        let upper = self.bins.iter().rev().find(|p| {
            upper_sum += p.1;
            upper_sum > tail
        });
        if let (Some(&(lower_hz, _)), Some(&(upper_hz, _))) = (lower, upper)
            && upper_hz > lower_hz
        {
            return Measurement::Occupied {
                lower_hz,
                upper_hz,
                width_hz: upper_hz - lower_hz,
                error_hz: f64::midpoint(lower_hz, upper_hz) - center,
            };
        }
        Measurement::Unresolved {
            reason: "Occupied power falls in one FFT bin. Decrease RBW or increase the power ratio.",
        }
    }
}
