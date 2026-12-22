//! Relative readings and single-range fixture compensation.
//!
//! The simulated fixture uses series impedance followed by shunt admittance,
//! as in figure 4-4 of Keysight's Impedance Measurement Handbook (5950-3000).
//! Both standards are measured at the same port as the device under test.

use super::{
    BTreeMap, ChannelId, Display, Frequency, Hold, ImpedanceTest, Measurement, Meter,
    PortImpedance, Range, Value,
};
use num_complex::Complex64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Standard {
    Open,
    Short,
}

#[derive(Debug, Clone)]
enum Step {
    Open,
    Short { open: Option<Complex64> },
}

#[derive(Debug, Clone, Default)]
pub struct Calibration {
    step: Option<Step>,
    corrections: BTreeMap<(Range, Option<Frequency>), Correction>,
}

#[derive(Debug, Clone)]
struct Correction {
    series: Complex64,
    shunt: Complex64,
}

fn components(
    port: PortImpedance,
    frequency: Option<Frequency>,
) -> Result<Option<Complex64>, &'static str> {
    Measurement::from_port(port, frequency)?;
    Ok(match port {
        PortImpedance::Open => None,
        PortImpedance::Short => Some(Complex64::ZERO),
        PortImpedance::Finite { impedance, .. } => {
            Some(Complex64::new(impedance.real, impedance.imaginary))
        }
    })
}

fn reciprocal(value: Complex64) -> Result<Complex64, &'static str> {
    let magnitude = value.norm();
    let result = (value.conj() / magnitude) / magnitude;
    if !result.is_finite() || result == Complex64::ZERO {
        return Err("Singular LCR fixture correction");
    }
    Ok(result)
}

impl Meter {
    pub(super) fn calibrated(&self) -> bool {
        self.fixed.is_some_and(|range| {
            self.calibration
                .corrections
                .contains_key(&(range, self.frequency()))
        })
    }

    #[must_use]
    pub const fn null_reference(&self) -> Option<f64> {
        self.null
    }

    /// Store the current displayed SI value, or leave relative mode.
    ///
    /// # Errors
    /// Requires a finite reference and rejects Hold in autorange.
    pub fn press_null(&mut self) -> Result<(), &'static str> {
        if self.null.take().is_some() {
            self.release_hold();
            return Ok(());
        }
        if self.fixed.is_none() && self.hold != Hold::Live {
            return Err("Release Hold before nulling in autorange");
        }
        let display = self.display().ok_or("Missing null reference")?;
        let Value::Number(reference) = display.primary else {
            return Err("Invalid null reference");
        };
        self.lock_display(display)?;
        self.null = Some(reference);
        Ok(())
    }

    pub(super) fn relative(&self, mut display: Display) -> Display {
        if let (Some(reference), Value::Number(value)) = (self.null, display.primary) {
            display.primary = Value::Number(value - reference);
            display.impedance = None;
        }
        display
    }

    #[must_use]
    pub const fn calibration_prompt(&self) -> Option<Standard> {
        match self.calibration.step {
            None => None,
            Some(Step::Open) => Some(Standard::Open),
            Some(Step::Short { .. }) => Some(Standard::Short),
        }
    }

    /// # Errors
    /// Open/short compensation needs a count reference from a live reading.
    pub fn begin_calibration(&mut self) -> Result<(), &'static str> {
        if self.fixed.is_none() {
            self.lock_display(
                self.display()
                    .ok_or("Measure a reference before calibration")?,
            )?;
        } else {
            self.resume();
        }
        self.calibration.step = Some(Step::Open);
        Ok(())
    }

    pub const fn cancel_calibration(&mut self) {
        self.calibration.step = None;
    }

    /// Capture one uncorrected standard. Commit only after both are valid.
    ///
    /// # Errors
    /// Refuses stale tests, wrong standards, and indistinguishable open and short readings.
    pub fn capture_standard(
        &mut self,
        standard: Standard,
        request: &ImpedanceTest,
        results: &BTreeMap<ChannelId, PortImpedance>,
    ) -> Result<(), &'static str> {
        if self.calibration_prompt() != Some(standard) {
            return Err("Unexpected LCR calibration standard");
        }
        let key = (
            self.fixed.ok_or("Missing calibration range")?,
            self.frequency(),
        );
        let value = components(self.raw_port(request, results)?, key.1)?;
        match self.calibration.step {
            Some(Step::Open) => {
                if value == Some(Complex64::ZERO) {
                    return Err("Open standard is shorted");
                }
                self.calibration.step = Some(Step::Short { open: value });
            }
            Some(Step::Short { open }) => {
                let series = value.ok_or("Short standard is open")?;
                let shunt = if let Some(open) = open {
                    if open.norm() <= series.norm() {
                        return Err("Open impedance must exceed short impedance");
                    }
                    reciprocal(open - series)?
                } else {
                    Complex64::ZERO
                };
                self.calibration
                    .corrections
                    .insert(key, Correction { series, shunt });
                self.calibration.step = None;
                self.last = None;
            }
            None => return Err("No pending calibration"),
        }
        Ok(())
    }

    pub(super) fn corrected(&self, port: PortImpedance) -> Result<Measurement, &'static str> {
        let frequency = self.frequency();
        let Some(correction) = self
            .fixed
            .and_then(|range| self.calibration.corrections.get(&(range, frequency)))
        else {
            return Measurement::from_port(port, frequency);
        };
        let Some(measured) = components(port, frequency)? else {
            return Ok(Measurement::Open);
        };
        let branch = measured - correction.series;
        if branch == Complex64::ZERO {
            return Ok(Measurement::Short);
        }
        let admittance = reciprocal(branch)? - correction.shunt;
        if admittance == Complex64::ZERO {
            return Ok(Measurement::Open);
        }
        let mut corrected = reciprocal(admittance)?;
        // Ignore roundoff from cancelling two complex fixture terms.
        let noise = corrected.norm() * 32.0 * f64::EPSILON;
        if corrected.re.abs() <= noise {
            corrected.re = 0.0;
        }
        if corrected.im.abs() <= noise {
            corrected.im = 0.0;
        }
        Measurement::from_components(corrected.re, corrected.im, frequency)
    }
}
