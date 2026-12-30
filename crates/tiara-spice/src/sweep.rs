use crate::Error;

/// Linear steps or a geometric progression, following `SpiceSharp`'s
/// `LinearSweep`, `DecadeSweep` and `OctaveSweep` enumerators.
#[derive(Clone, Debug)]
pub struct Sweep {
    start: f64,
    spacing: Spacing,
    index: u32,
    steps: u32,
}

#[derive(Clone, Debug)]
enum Spacing {
    Linear(f64),
    Logarithmic(f64),
}

fn count(value: f64) -> Result<u32, Error> {
    if !(0.0..f64::from(i32::MAX)).contains(&value) {
        return Err(Error::InvalidSweep);
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Ok(value as u32)
}

impl Sweep {
    /// Step from start towards stop. A partial final interval is excluded.
    ///
    /// # Errors
    /// Rejects nonfinite, zero or misdirected steps and oversized sweeps.
    pub fn linear(start: f64, stop: f64, increment: f64) -> Result<Self, Error> {
        if !increment.is_finite() || increment == 0.0 {
            return Err(Error::InvalidSweep);
        }
        let steps = count(((stop - start) / increment).floor())?;
        let end = f64::from(steps).mul_add(increment, start);
        if !end.is_finite() {
            return Err(Error::InvalidSweep);
        }
        Ok(Self {
            start,
            spacing: Spacing::Linear(end),
            index: 0,
            steps,
        })
    }

    /// # Errors
    /// Requires finite nonzero endpoints of the same sign, nonzero resolution and a representable count.
    pub fn decade(start: f64, stop: f64, points: u32) -> Result<Self, Error> {
        Self::logarithmic(start, stop, points, std::f64::consts::LN_10)
    }

    /// # Errors
    /// Requires finite nonzero endpoints of the same sign, nonzero resolution and a representable count.
    pub fn octave(start: f64, stop: f64, points: u32) -> Result<Self, Error> {
        Self::logarithmic(start, stop, points, std::f64::consts::LN_2)
    }

    fn logarithmic(start: f64, stop: f64, points: u32, log_base: f64) -> Result<Self, Error> {
        if points == 0
            || start == 0.0
            || stop == 0.0
            || start.is_sign_negative() != stop.is_sign_negative()
        {
            return Err(Error::InvalidSweep);
        }
        let ratio = (log_base / f64::from(points)).exp();
        let intervals = (stop / start).log(ratio).round_ties_even();
        let steps = count(intervals.abs())?;
        let factor = if intervals < 0.0 { 1.0 / ratio } else { ratio };
        Ok(Self {
            start,
            spacing: Spacing::Logarithmic(factor),
            index: 0,
            steps,
        })
    }
}

impl Iterator for Sweep {
    type Item = f64;
    fn next(&mut self) -> Option<f64> {
        if self.index > self.steps {
            return None;
        }
        let value = match self.spacing {
            Spacing::Linear(end) if self.steps > 0 => {
                let fraction = f64::from(self.index) / f64::from(self.steps);
                end.mul_add(fraction, self.start * (1.0 - fraction))
            }
            Spacing::Logarithmic(factor) => {
                let current = self.start;
                self.start *= factor;
                current
            }
            Spacing::Linear(_) => self.start,
        };
        self.index += 1;
        Some(value)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = (self.steps + 1 - self.index) as usize;
        (n, Some(n))
    }
}
impl ExactSizeIterator for Sweep {}
impl std::iter::FusedIterator for Sweep {}
