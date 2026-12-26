use super::{ChannelId, Frame, Sample};

/// Voltage at a probe or driven terminal, or current through a series branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Quantity {
    Volts,
    Amperes,
}

impl Quantity {
    pub(super) fn read(self, frame: &Frame, channel: ChannelId) -> Result<f64, String> {
        match (self, frame.sample(channel)) {
            (Self::Volts, Some(Sample::Volts(v))) => Ok(v),
            (Self::Volts, Some(Sample::Terminal(pair))) => Ok(pair.volts),
            (Self::Amperes, Some(Sample::Amperes(i))) => Ok(i),
            (Self::Volts, _) => Err("Missing voltage on this channel".into()),
            (Self::Amperes, _) => Err("Missing series current on this channel".into()),
        }
    }
}

/// Statistics for one channel over equally spaced simulation ticks.
#[derive(Debug, Clone, Copy)]
pub struct SampleWindow {
    first_ps: u64,
    last_ps: u64,
    mean: f64,
    variance: f64,
}

impl SampleWindow {
    #[must_use]
    pub const fn first_ps(self) -> u64 {
        self.first_ps
    }

    #[must_use]
    pub const fn last_ps(self) -> u64 {
        self.last_ps
    }

    /// Signed DC component in SI units.
    #[must_use]
    pub const fn mean(self) -> f64 {
        self.mean
    }

    /// Root mean square after removing the DC component.
    ///
    /// # Errors
    /// Requires at least two samples and a finite mean square.
    pub fn ac_rms(self) -> Result<f64, String> {
        if self.first_ps == self.last_ps {
            return Err("AC RMS needs multiple samples".into());
        }
        let rms = self.variance.sqrt();
        if !rms.is_finite() {
            return Err("AC RMS exceeds the numerical range".into());
        }
        Ok(rms)
    }
}

/// Reduce one channel of a settled batch without retaining any frames.
/// For periodic signals use whole cycles and omit the repeated endpoint.
///
/// # Errors
/// Rejects empty or nonuniform windows, missing or incompatible samples,
/// reversed or repeated ticks and non-finite means.
pub fn sample_window(
    frames: &[Frame],
    channel: ChannelId,
    quantity: Quantity,
) -> Result<SampleWindow, String> {
    let first_ps = frames.first().ok_or("Missing instrument samples")?.at_ps();
    let mut last_ps = first_ps;
    let mut step = None;
    let (mut count, mut mean, mut sum_sq) = (0.0, 0.0, 0.0);
    for frame in frames {
        if count > 0.0 {
            let dt = frame.at_ps().saturating_sub(last_ps);
            if dt == 0 || step.is_some_and(|expected| dt != expected) {
                return Err("Samples must advance at a uniform interval".into());
            }
            step = Some(dt);
        }
        last_ps = frame.at_ps();
        let value = quantity.read(frame, channel)?;
        // Welford's recurrence avoids subtracting two nearly equal squares
        // when a small AC signal rides on a large DC offset.
        count += 1.0;
        let delta = value - mean;
        mean += delta / count;
        sum_sq = delta.mul_add(value - mean, sum_sq);
    }
    if !mean.is_finite() {
        return Err("Sample mean exceeds the numerical range".into());
    }
    Ok(SampleWindow {
        first_ps,
        last_ps,
        mean,
        variance: sum_sq / count,
    })
}
