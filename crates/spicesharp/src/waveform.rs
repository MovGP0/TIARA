//! Source shapes from `SpiceSharp.Components.Waveforms`. Phases are given in degrees.
use crate::{Error, Point, Transient};
mod schedule;
pub use schedule::{AdaptivePoint, TransientAccuracy};
use std::f64::consts::TAU;

#[derive(Clone, Copy, Debug)]
struct Tone {
    omega: f64,
    phase: f64,
}

impl Tone {
    fn new(hz: f64, phase: f64) -> Result<Self, Error> {
        let omega = TAU * hz;
        if hz < 0.0 || !omega.is_finite() || !phase.is_finite() {
            return Err(invalid());
        }
        Ok(Self {
            omega,
            phase: phase.to_radians(),
        })
    }

    const fn angle(self, t: f64) -> f64 {
        self.omega.mul_add(t, self.phase)
    }
}

#[derive(Clone, Debug)]
enum Shape {
    Sine {
        tone: Tone,
        damping: f64,
    },
    Pulse {
        rise: f64,
        width: f64,
        fall: f64,
        period: f64,
    },
    Pwl(Vec<(f64, f64)>),
    Am {
        carrier: Tone,
        signal: Tone,
    },
    Sffm {
        carrier: Tone,
        signal: Tone,
        index: f64,
    },
}

/// A validated source function evaluated at absolute times in seconds.
#[derive(Clone, Debug)]
pub struct Waveform {
    offset: f64,
    amplitude: f64,
    delay: f64,
    shape: Shape,
}

fn invalid() -> Error {
    Error::InvalidValue("waveform".into())
}

impl Waveform {
    fn new(offset: f64, amplitude: f64, delay: f64, shape: Shape) -> Result<Self, Error> {
        if ![offset, amplitude, delay].into_iter().all(f64::is_finite) {
            return Err(invalid());
        }
        Ok(Self {
            offset,
            amplitude,
            delay,
            shape,
        })
    }

    /// # Errors
    /// Requires finite parameters and a nonnegative frequency.
    pub fn sine(
        offset: f64,
        amplitude: f64,
        hz: f64,
        delay: f64,
        damping: f64,
        phase: f64,
    ) -> Result<Self, Error> {
        if !damping.is_finite() {
            return Err(invalid());
        }
        Self::new(
            offset,
            amplitude,
            delay,
            Shape::Sine {
                tone: Tone::new(hz, phase)?,
                damping,
            },
        )
    }

    /// # Errors
    /// Requires nonnegative rise, fall and width fitting in a positive
    /// period. A positive infinite period represents a single pulse.
    pub fn pulse(
        low: f64,
        high: f64,
        delay: f64,
        rise: f64,
        fall: f64,
        width: f64,
        period: f64,
    ) -> Result<Self, Error> {
        if ![rise, fall, width]
            .into_iter()
            .all(|v| v.is_finite() && v >= 0.0)
            || period.is_nan()
            || period <= 0.0
            || period < rise + width + fall
        {
            return Err(invalid());
        }
        Self::new(
            low,
            high - low,
            delay,
            Shape::Pulse {
                rise,
                width,
                fall,
                period,
            },
        )
    }

    /// Piecewise linear interpolation with constant endpoints.
    ///
    /// # Errors
    /// Requires finite points in strictly increasing time order.
    pub fn pwl(points: impl IntoIterator<Item = (f64, f64)>) -> Result<Self, Error> {
        let points: Vec<_> = points.into_iter().collect();
        if points.is_empty()
            || points.iter().any(|(t, v)| !t.is_finite() || !v.is_finite())
            || points.windows(2).any(|p| p[0].0 >= p[1].0)
        {
            return Err(invalid());
        }
        Self::new(0.0, 1.0, 0.0, Shape::Pwl(points))
    }

    /// Amplitude modulation. The offset is applied to the modulation envelope.
    ///
    /// # Errors
    /// Requires finite parameters and nonnegative frequencies.
    pub fn am(
        amplitude: f64,
        offset: f64,
        modulation_hz: f64,
        carrier_hz: f64,
        delay: f64,
        carrier_phase: f64,
        signal_phase: f64,
    ) -> Result<Self, Error> {
        Self::new(
            offset,
            amplitude,
            delay,
            Shape::Am {
                carrier: Tone::new(carrier_hz, carrier_phase)?,
                signal: Tone::new(modulation_hz, signal_phase)?,
            },
        )
    }

    /// Single-frequency frequency modulation.
    ///
    /// # Errors
    /// Requires finite parameters and nonnegative frequencies.
    pub fn sffm(
        offset: f64,
        amplitude: f64,
        carrier_hz: f64,
        index: f64,
        signal_hz: f64,
        carrier_phase: f64,
        signal_phase: f64,
    ) -> Result<Self, Error> {
        if !index.is_finite() {
            return Err(invalid());
        }
        Self::new(
            offset,
            amplitude,
            0.0,
            Shape::Sffm {
                carrier: Tone::new(carrier_hz, carrier_phase)?,
                signal: Tone::new(signal_hz, signal_phase)?,
                index,
            },
        )
    }

    /// Evaluate without mutating state, including on retries and backward seeks.
    ///
    /// # Errors
    /// Rejects nonfinite times or results.
    pub fn at(&self, time: f64) -> Result<f64, Error> {
        let t = time - self.delay;
        if !t.is_finite() {
            return Err(invalid());
        }
        let value = match &self.shape {
            Shape::Sine { tone, damping } => {
                if t <= 0.0 {
                    self.offset
                } else {
                    self.amplitude
                        .mul_add(tone.angle(t).sin() * (-t * damping).exp(), self.offset)
                }
            }
            Shape::Pulse {
                rise,
                width,
                fall,
                period,
            } => {
                let x = if t > *period { t % period } else { t };
                let fraction = if x <= 0.0 || x >= rise + width + fall {
                    0.0
                } else if x < *rise {
                    x / rise
                } else if x <= rise + width {
                    1.0
                } else {
                    1.0 - (x - rise - width) / fall
                };
                self.amplitude.mul_add(fraction, self.offset)
            }
            Shape::Pwl(points) => {
                let i = points.partition_point(|p| p.0 <= t);
                if i == 0 {
                    points[0].1
                } else if i == points.len() {
                    points[i - 1].1
                } else {
                    let (t0, v0) = points[i - 1];
                    let (t1, v1) = points[i];
                    (v1 - v0).mul_add((t - t0) / (t1 - t0), v0)
                }
            }
            Shape::Am { carrier, signal } => {
                if t <= 0.0 {
                    0.0
                } else {
                    self.amplitude * (self.offset + signal.angle(t).sin()) * carrier.angle(t).sin()
                }
            }
            Shape::Sffm {
                carrier,
                signal,
                index,
            } => self.amplitude.mul_add(
                index.mul_add(signal.angle(t).sin(), carrier.angle(t)).sin(),
                self.offset,
            ),
        };
        if !value.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok(value)
    }

    /// Derivative immediately after a source corner, excluding any impulse.
    /// The result is in source units per second.
    ///
    /// # Errors
    /// Rejects invalid times, unresolved pulse corners and nonfinite slopes.
    pub fn right_slope(&self, time: f64) -> Result<f64, Error> {
        let t = time - self.delay;
        if !t.is_finite() {
            return Err(invalid());
        }
        let slope = match &self.shape {
            Shape::Pwl(points) => {
                let i = points.partition_point(|p| p.0 <= t);
                if i == 0 || i == points.len() {
                    return Ok(0.);
                }
                let (t0, v0) = points[i - 1];
                let (t1, v1) = points[i];
                (v1 - v0) / (t1 - t0)
            }
            Shape::Sffm {
                carrier,
                signal,
                index,
            } => {
                let (s, c) = signal.angle(t).sin_cos();
                let phase = index.mul_add(s, carrier.angle(t));
                let frequency = index.mul_add(signal.omega * c, carrier.omega);
                self.amplitude * phase.cos() * frequency
            }
            _ if t < 0. => 0.,
            Shape::Pulse { .. } => self.pulse_segment(time)?.slope,
            Shape::Sine { tone, damping } => {
                let (s, c) = tone.angle(t).sin_cos();
                self.amplitude * (-t * damping).exp() * tone.omega.mul_add(c, -damping * s)
            }
            Shape::Am { carrier, signal } => {
                let (s, c) = signal.angle(t).sin_cos();
                let (carrier_sin, carrier_cos) = carrier.angle(t).sin_cos();
                self.amplitude
                    * (signal.omega * c)
                        .mul_add(carrier_sin, (self.offset + s) * carrier.omega * carrier_cos)
            }
        };
        if slope.is_finite() {
            Ok(slope)
        } else {
            Err(Error::NonFinite)
        }
    }

    /// First source breakpoint strictly after the supplied time.
    #[must_use]
    pub fn next_breakpoint(&self, time: f64) -> Option<f64> {
        if time < self.delay && !matches!(self.shape, Shape::Pwl(_) | Shape::Sffm { .. }) {
            return Some(self.delay);
        }
        match &self.shape {
            Shape::Pulse { .. } => self.pulse_segment(time).ok()?.corner,
            Shape::Pwl(points) => points
                .get(points.partition_point(|p| p.0 <= time))
                .map(|p| p.0),
            _ => None,
        }
    }
}

impl<'a> Transient<'_, 'a> {
    /// Sample waveforms at the requested time and advance by one interval.
    /// Include intermediate breakpoints when choosing the time grid.
    ///
    /// # Errors
    /// Reports waveform evaluation errors or failures from [`Self::step`].
    pub fn step_waveforms(
        &mut self,
        time: f64,
        sources: &[(&str, &Waveform)],
    ) -> Result<Point<'a, f64>, Error> {
        let overrides = sources
            .iter()
            .map(|(name, wave)| Ok((*name, wave.at(time)?)))
            .collect::<Result<Vec<_>, Error>>()?;
        self.step(time, &overrides)
    }
}
