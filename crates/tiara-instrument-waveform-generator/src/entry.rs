//! Alternate entries for the same nominal signal across the selected load.
//! Values exclude offset and any clipping by the generator's output stage.
use crate::{Channel, Mode, Shape, Trigger};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Entry {
    PeriodSeconds(f64),
    HighVolts(f64),
    LowVolts(f64),
    RmsVolts(f64),
    Dbm(f64),
    WidthSeconds(f64),
}

impl Channel {
    /// Mean-square AC voltage per squared Vpp for the carrier alone.
    fn variance_factor(&self) -> Option<f64> {
        let duty = self.duty_percent / 100.;
        match self.shape {
            Shape::Dc | Shape::Noise => None,
            Shape::Sine | Shape::Harmonic => Some(1. / 8.),
            Shape::Square => Some(duty * (1. - duty)),
            Shape::Ramp => Some(1. / 12.),
            // Two centered linear edges preserve the mean. Each reduces
            // the mean square by its full fractional duration divided by 6.
            Shape::Pulse => {
                let edge_fraction =
                    1.25 * (self.rise_seconds + self.fall_seconds) * self.frequency_hz;
                Some(duty.mul_add(1. - duty, -edge_fraction / 6.))
            }
            Shape::Arbitrary => self.arbitrary_factor(),
        }
    }

    fn arbitrary_factor(&self) -> Option<f64> {
        let first = *self.samples.first()?;
        let n = self.point_count();
        let mean = first + self.samples.iter().map(|x| x - first).sum::<f64>() / n;
        let mut sum = 0.;
        let mut a = self.samples.last()? - mean;
        for &sample in &self.samples {
            let b = sample - mean;
            if self.point_rate().is_some() {
                sum = b.mul_add(b, sum);
            } else {
                // Integral of the squared line between successive points.
                sum += (a.mul_add(a + b, b * b)) / 3.;
            }
            a = b;
        }
        Some(sum / (4. * n))
    }

    fn harmonic_power(&self) -> f64 {
        if self.shape == Shape::Harmonic {
            self.harmonics
                .active()
                .map(|(_, h)| h.amplitude_vpp.powi(2) / 8.)
                .sum()
        } else {
            0.
        }
    }

    /// Nominal AC RMS during playback. A burst's idle time is excluded.
    #[must_use]
    pub fn rms_volts(&self) -> Option<f64> {
        let variance = self
            .amplitude_vpp
            .powi(2)
            .mul_add(self.variance_factor()?, self.harmonic_power());
        Some(variance.sqrt())
    }

    /// Nominal AC power in dBm, defined only for a finite load and positive RMS.
    #[must_use]
    pub fn dbm(&self) -> Option<f64> {
        let rms = self.rms_volts()?;
        let watts = rms.powi(2) / self.load_ohms?;
        (watts > 0.).then(|| 10. * (watts * 1000.).log10())
    }

    fn set_rms(&mut self, rms: f64) -> Result<(), String> {
        let factor = self
            .variance_factor()
            .filter(|f| *f > 0.)
            .ok_or("RMS entry requires a varying periodic waveform")?;
        if !rms.is_finite() || rms < 0. {
            return Err("Use a finite nonnegative RMS voltage".into());
        }
        let fixed = self.harmonic_power();
        let square = rms.mul_add(rms, -fixed);
        if square < -8. * f64::EPSILON * fixed {
            return Err("Requested RMS is below the contribution of the selected harmonics".into());
        }
        self.amplitude_vpp = (square.max(0.) / factor).sqrt();
        Ok(())
    }

    /// Apply a linked front-panel entry. A rejected edit changes no settings.
    ///
    /// # Errors
    /// Refuses incompatible modes, non-finite quantities and out-of-range results.
    pub fn apply_entry(&mut self, entry: Entry) -> Result<(), String> {
        let mut next = self.clone();
        match entry {
            Entry::PeriodSeconds(s) => {
                if self.fundamental_hz().is_none() || self.point_rate().is_some() {
                    return Err("Period entry requires frequency playback".into());
                }
                next.frequency_hz = s.recip();
                if next.mode == Mode::Burst && next.burst.trigger == Trigger::Internal {
                    next.burst_period_seconds =
                        next.burst_period_seconds.max(next.minimum_period());
                }
                if next.mode == Mode::Sweep {
                    let start = next.frequency_hz;
                    let stop = next.stop_hz;
                    next.sweep.marker_hz = next
                        .sweep
                        .marker_hz
                        .map(|hz| hz.clamp(start.min(stop), start.max(stop)));
                }
            }
            Entry::HighVolts(_) | Entry::LowVolts(_) if self.shape == Shape::Dc => {
                return Err("Set DC voltage with offset".into());
            }
            Entry::HighVolts(high) => {
                let low = self.offset_volts - self.amplitude_vpp / 2.;
                next.amplitude_vpp = high - low;
                next.offset_volts = low.midpoint(high);
            }
            Entry::LowVolts(low) => {
                let high = self.offset_volts + self.amplitude_vpp / 2.;
                next.amplitude_vpp = high - low;
                next.offset_volts = low.midpoint(high);
            }
            Entry::RmsVolts(rms) => next.set_rms(rms)?,
            Entry::Dbm(dbm) => {
                let load = self
                    .load_ohms
                    .ok_or("Set a finite load before entering dBm")?;
                let rms = (load * 0.001 * 10_f64.powf(dbm / 10.)).sqrt();
                if rms <= 0. {
                    return Err("dBm must represent positive power".into());
                }
                next.set_rms(rms)?;
            }
            Entry::WidthSeconds(width) => {
                if self.shape != Shape::Pulse {
                    return Err("Width entry requires a pulse".into());
                }
                next.duty_percent = width * self.frequency_hz * 100.;
            }
        }
        if self.shape == Shape::Pulse
            && matches!(entry, Entry::PeriodSeconds(_) | Entry::WidthSeconds(_))
        {
            let bound = (0.625 * next.width_seconds()).max(10e-9);
            next.rise_seconds = self.rise_seconds.min(bound);
            next.fall_seconds = self.fall_seconds.min(bound);
        }
        next.validate()?;
        *self = next;
        Ok(())
    }
}
