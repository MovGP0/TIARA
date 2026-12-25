//! Differential transmission lines with constant wave impedance and delay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransmissionLine<'a> {
    /// Positive and negative terminals at the far end of the line.
    pub far: [&'a str; 2],
    /// Characteristic impedance in ohms.
    pub impedance: f64,
    /// One-way propagation time in seconds.
    pub delay: f64,
}
impl TransmissionLine<'_> {
    pub(super) const fn valid(self) -> bool {
        self.impedance.is_finite()
            && self.impedance > 0.
            && self.delay.is_finite()
            && self.delay > 0.
    }
}

use crate::{Circuit, Element, Error, Point};
use std::collections::VecDeque;

impl<'a> Element<'a> {
    pub(crate) fn wave_line(&self) -> Option<(TransmissionLine<'a>, f64)> {
        match *self {
            Self::Line(line) => Some((line, 1.)),
            Self::DistributedLine(far, model) => model.distortionless(far),
            _ => None,
        }
    }
}

impl Circuit<'_> {
    /// Bind delayed incident waves for one externally scheduled time solve.
    /// The two values are V + Z₀I from the opposite ports one delay earlier.
    /// Supply unattenuated outgoing samples. The solver applies the one-way
    /// attenuation once when the wave reaches the receiving port.
    /// Provide every line exactly once. Discard this circuit after the trial.
    ///
    /// # Errors
    /// Rejects missing or duplicate lines and nonfinite wave values.
    pub fn with_line_inputs<'s>(
        mut self,
        values: impl IntoIterator<Item = (&'s str, [f64; 2])>,
    ) -> Result<Self, Error> {
        let mut inputs = std::collections::BTreeMap::new();
        for (name, waves) in values {
            if !waves.into_iter().all(f64::is_finite) {
                return Err(Error::InvalidValue(name.into()));
            }
            if inputs.insert(name, waves).is_some() {
                return Err(Error::Duplicate(name.into()));
            }
        }
        for d in &self.devices {
            if d.element.wave_line().is_some() {
                let waves = inputs
                    .remove(d.name)
                    .ok_or_else(|| Error::Unknown(d.name.into()))?;
                self.line_inputs.insert(d.name, waves);
            }
        }
        if let Some((name, _)) = inputs.first_key_value() {
            return Err(Error::Unknown((*name).into()));
        }
        Ok(self)
    }
}

impl Point<'_, f64> {
    /// Outgoing V + Z₀I at the local and remote ports (twice the traveling voltage).
    ///
    /// # Errors
    /// Returns an error for an unknown line, missing node or nonfinite wave.
    pub fn outgoing_waves(
        &self,
        name: &str,
        near: [&str; 2],
        line: TransmissionLine<'_>,
    ) -> Result<[f64; 2], Error> {
        let currents = self.line_currents(name)?;
        let mut waves = [0.; 2];
        for (i, [p, n]) in [near, line.far].into_iter().enumerate() {
            waves[i] = line
                .impedance
                .mul_add(currents[i], self.voltage(p)? - self.voltage(n)?);
            if !waves[i].is_finite() {
                return Err(Error::NonFinite);
            }
        }
        Ok(waves)
    }
}

#[derive(Clone, Debug)]
struct Sample {
    arrival: f64,
    left: [f64; 2],
    right: [f64; 2],
}

/// One line's accepted history. Store arrival times to avoid cancellation
/// when looking up a sample one propagation delay in the past.
#[derive(Clone, Debug)]
pub struct LineHistory {
    delay: f64,
    samples: VecDeque<Sample>,
    events: VecDeque<(f64, bool)>,
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 8. * f64::EPSILON * a.abs().max(b.abs())
}

impl LineHistory {
    /// Initialize constant DC prehistory from outgoing V + Z₀I at each port.
    ///
    /// # Errors
    /// The delay must be positive and the inputs finite.
    pub fn new(delay: f64, initial: [f64; 2]) -> Result<Self, Error> {
        if !delay.is_finite() || delay <= 0. || !initial.into_iter().all(f64::is_finite) {
            return Err(Error::InvalidValue("line prehistory".into()));
        }
        Ok(Self {
            delay,
            samples: VecDeque::from([Sample {
                arrival: delay,
                left: initial,
                right: initial,
            }]),
            events: VecDeque::new(),
        })
    }

    /// The next delayed breakpoint after `at`, and whether it is a jump.
    #[must_use]
    pub fn next_event(&self, at: f64) -> Option<(f64, bool)> {
        self.events
            .iter()
            .copied()
            .find(|&(t, _)| t > at && !same(t, at))
    }

    /// Return the two incoming waves. Choose the left side to integrate
    /// up to a jump and the right side for the subsequent fixed-storage solve.
    ///
    /// # Errors
    /// Extrapolation beyond the last accepted wave is not allowed.
    pub fn incoming(&self, time: f64, right: bool) -> Result<[f64; 2], Error> {
        self.sample(time, right, false)
    }

    pub(crate) fn sample(&self, time: f64, right: bool, strict: bool) -> Result<[f64; 2], Error> {
        let coincident = |arrival: f64| {
            if strict {
                time.to_bits() == arrival.to_bits()
            } else {
                same(time, arrival)
            }
        };
        if !time.is_finite() || time < 0. {
            return Err(Error::InvalidValue("line time".into()));
        }
        let j = self
            .samples
            .partition_point(|s| s.arrival < time && !coincident(s.arrival));
        let end = self
            .samples
            .get(j)
            .ok_or_else(|| Error::InvalidValue("step exceeds transmission delay".into()))?;
        let [a, b] = if coincident(end.arrival) {
            if right { end.right } else { end.left }
        } else if j == 0 {
            end.left
        } else {
            let start = &self.samples[j - 1];
            let u = (time - start.arrival) / (end.arrival - start.arrival);
            std::array::from_fn(|i| u.mul_add(end.left[i], (1. - u) * start.right[i]))
        };
        Ok([b, a])
    }

    // When sharing a timeline with a convolution line keep exact timestamps
    // for the wavefront, just as for each stored integration endpoint.
    pub(crate) fn mark(&mut self) {
        if let Some(last) = self.samples.back()
            && self.events.back().is_none_or(|(t, _)| *t < last.arrival)
        {
            self.events.push_back((last.arrival, false));
        }
    }

    pub(crate) fn limit(&self, at: f64, until: f64, corner: bool) -> (f64, bool) {
        let stop = until.min(at + self.delay);
        if let Some(&(time, _)) = self.events.iter().find(|(t, _)| *t > at && *t <= stop) {
            return (time, true);
        }
        (stop, corner && stop >= until)
    }

    pub(crate) fn jump(&self, time: f64) -> bool {
        self.samples.front().is_some_and(|s| {
            s.arrival.to_bits() == time.to_bits()
                && s.left
                    .iter()
                    .zip(s.right)
                    .any(|(l, r)| l.to_bits() != r.to_bits())
        })
    }

    /// Hold the most recent outgoing wave up to a localized switch transition.
    /// Call `record` at the same time with the post-transition value.
    ///
    /// # Errors
    /// Rejects invalid or reversed transition times.
    pub fn hold_until(&mut self, time: f64) -> Result<(), Error> {
        let prior = self.samples.back().ok_or(Error::NonFinite)?.right;
        self.record(time, prior, true)
    }

    /// Commit outgoing waves at an accepted time. Repeating the same time
    /// supplies the right side of a jump. Flag corners that need a delayed step.
    ///
    /// # Errors
    /// Rejects a nonfinite, reversed or unrepresentable sample.
    pub fn record(&mut self, time: f64, waves: [f64; 2], corner: bool) -> Result<(), Error> {
        let arrival = time + self.delay;
        if !arrival.is_finite()
            || time < 0.
            || arrival <= time
            || !waves.into_iter().all(f64::is_finite)
        {
            return Err(Error::InvalidValue("delayed wave".into()));
        }
        let Some(last) = self.samples.back_mut() else {
            return Err(Error::NonFinite);
        };
        if arrival < last.arrival {
            return Err(Error::InvalidValue("line time order".into()));
        }
        let jump = if arrival.to_bits() == last.arrival.to_bits() {
            last.right = waves;
            last.left
                .iter()
                .zip(waves)
                .any(|(l, r)| l.to_bits() != r.to_bits())
        } else {
            self.samples.push_back(Sample {
                arrival,
                left: waves,
                right: waves,
            });
            false
        };
        if corner || jump {
            if let Some((at, is_jump)) = self.events.back_mut()
                && at.to_bits() == arrival.to_bits()
            {
                *is_jump |= jump;
            } else {
                self.events.push_back((arrival, jump));
            }
        }
        while self.samples.get(1).is_some_and(|s| s.arrival <= time) {
            self.samples.pop_front();
        }
        while self.events.front().is_some_and(|(t, _)| *t <= time) {
            self.events.pop_front();
        }
        Ok(())
    }
}
