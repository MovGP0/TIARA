//! Automatically land on source corners without changing the manual sampling API.
use super::{Error, Point, Shape, Transient, Waveform, invalid};

use crate::analysis::transient::StepMode;

mod adaptive;
pub use adaptive::{AdaptivePoint, TransientAccuracy};

const MAX_STEPS: usize = 1_000_000;

pub(super) struct PulseSegment {
    pub left: f64,
    pub corner: Option<f64>,
    pub jump: f64,
    pub slope: f64,
}

impl Waveform {
    // At repeated pulses, derive all corners from the cycle number. Rounding
    // of (t-delay)/period can select a neighbouring cycle at an exact edge.
    fn cycle(&self, time: f64, period: f64) -> Result<(f64, f64), Error> {
        if period.is_infinite() {
            return Ok((self.delay, f64::INFINITY));
        }
        let index = ((time - self.delay) / period).floor();
        for k in [index, index - 1., index + 1.] {
            let from = k.mul_add(period, self.delay);
            let to = (k + 1.).mul_add(period, self.delay);
            if from <= time && time < to {
                return Ok((from, to));
            }
        }
        Err(invalid())
    }

    // Value approached from the left and the next strictly later corner.
    // A zero fall therefore stays high up to and including the last step
    // into the edge. Sampling the low value there would lose a whole step.
    pub(super) fn pulse_segment(&self, time: f64) -> Result<PulseSegment, Error> {
        let Shape::Pulse {
            rise,
            width,
            fall,
            period,
        } = self.shape
        else {
            return Err(invalid());
        };
        if time < self.delay {
            return Ok(PulseSegment {
                left: self.offset,
                corner: Some(self.delay),
                jump: 0.,
                slope: 0.,
            });
        }
        let (start, next) = self.cycle(time, period)?;
        let edge = |dt: f64| {
            if dt.to_bits() == period.to_bits() {
                next
            } else {
                start + dt
            }
        };
        let peak = edge(rise);
        let down = edge(rise + width);
        let end = edge(rise + width + fall);
        if (rise > 0. && peak <= start)
            || (width > 0. && down <= peak)
            || (fall > 0. && end <= down)
            || end > next
            || (rise + width + fall < period && end >= next)
        {
            return Err(invalid());
        }
        let fraction = if time <= start {
            f64::from(start > self.delay && fall == 0. && end >= next)
        } else if time < peak {
            (time - start) / (peak - start)
        } else if time <= down {
            1.
        } else if time < end {
            (end - time) / (end - down)
        } else {
            0.
        };
        let value = self.amplitude.mul_add(fraction, self.offset);
        if !value.is_finite() {
            return Err(Error::NonFinite);
        }
        let corner = [peak, down, end, next]
            .into_iter()
            .find(|&at| at > time && at.is_finite());
        let right = if time <= start {
            f64::from(rise == 0. && (width > 0. || fall > 0.))
        } else if time >= end {
            0.
        } else {
            fraction
        };
        let slope = if time < peak {
            self.amplitude / (peak - start)
        } else if time >= down && time < end {
            -self.amplitude / (end - down)
        } else {
            0.
        };
        Ok(PulseSegment {
            left: value,
            corner,
            jump: self.amplitude * (right - fraction),
            slope,
        })
    }

    fn jump(&self, time: f64) -> Result<f64, Error> {
        let delay = time.to_bits() == self.delay.to_bits();
        match self.shape {
            Shape::Pulse { .. } => Ok(self.pulse_segment(time)?.jump),
            Shape::Sine { tone, .. } if delay => Ok(self.amplitude * tone.phase.sin()),
            Shape::Am { carrier, signal } if delay => {
                Ok(self.amplitude * (self.offset + signal.phase.sin()) * carrier.phase.sin())
            }
            _ => Ok(0.),
        }
    }

    fn approaching(&self, time: f64) -> Result<f64, Error> {
        if matches!(self.shape, Shape::Pulse { .. }) {
            Ok(self.pulse_segment(time)?.left)
        } else {
            self.at(time)
        }
    }

    fn corner(&self, time: f64) -> Result<Option<f64>, Error> {
        if matches!(self.shape, Shape::Pulse { .. }) {
            Ok(self.pulse_segment(time)?.corner)
        } else {
            Ok(self.next_breakpoint(time))
        }
    }
}

fn boundary(
    at: f64,
    until: f64,
    limit: f64,
    sources: &[(&str, &Waveform)],
) -> Result<(f64, bool), Error> {
    let mut corner = f64::INFINITY;
    for (_, wave) in sources {
        if let Some(t) = wave.corner(at)? {
            corner = corner.min(t);
        }
    }
    // Snap only an arithmetic subdivision to a nearby boundary. Never
    // merge distinct waveform edges, even when the pulse is very narrow.
    let bound = until.min(corner);
    let proposed = at + limit;
    if proposed <= at {
        return Err(Error::InvalidValue("waveform time resolution".into()));
    }
    let next = if proposed > at.midpoint(bound) && bound - proposed <= 4. * f64::EPSILON * bound {
        bound
    } else {
        proposed
    };
    Ok((next, next >= corner))
}

fn check_limits(start: f64, until: f64, max_step: f64) -> Result<(), Error> {
    if !until.is_finite()
        || until <= start
        || !max_step.is_finite()
        || max_step <= 0.
        || (until - start) / max_step > 1_000_000.
    {
        return Err(Error::InvalidValue(
            "waveform time span or step limit".into(),
        ));
    }
    Ok(())
}

impl<'a> Transient<'_, 'a> {
    fn step_left(
        &mut self,
        time: f64,
        sources: &[(&str, &Waveform)],
    ) -> Result<Point<'a, f64>, Error> {
        self.launch_waveforms(sources)?;
        self.sample_left(time, sources)
    }

    fn launch_waveforms(&mut self, sources: &[(&str, &Waveform)]) -> Result<(), Error> {
        let mut jumps = Vec::new();
        for &(name, wave) in sources {
            let change = wave.jump(self.time())?;
            if change != 0. {
                jumps.push((name, change));
            }
        }
        if !jumps.is_empty() {
            crate::topology::check_jumps(self.circuit, &jumps)?;
        }
        let mut changed = !jumps.is_empty();
        if self.time() == 0. {
            for &(name, w) in sources {
                let initial = w.approaching(0.)?;
                changed |= self.circuit.devices.iter().any(|d| {
                    use crate::Element::{Voltage,Current};
                    d.name == name && matches!(d.element, Voltage(dc) | Current(dc) if (dc - initial).abs() > 0.)
                });
            }
        }
        if self.needs_edge(changed) {
            self.record_waveforms(sources, true)?;
        }
        Ok(())
    }

    /// Return the instantaneous right limit without advancing time. Include
    /// every driven source. A prescribed rail contributes its outgoing slope
    /// when a loop fixes the voltage across capacitive gate junctions.
    ///
    /// # Errors
    /// Reports waveform evaluation errors and failures from [`Self::settle_lines`].
    pub fn settle_waveforms(
        &mut self,
        sources: &[(&str, &Waveform)],
    ) -> Result<Point<'a, f64>, Error> {
        self.record_waveforms(sources, false)
    }

    fn record_waveforms(
        &mut self,
        sources: &[(&str, &Waveform)],
        launch: bool,
    ) -> Result<Point<'a, f64>, Error> {
        let now = self.time();
        let right = sources
            .iter()
            .map(|(name, w)| Ok((*name, w.approaching(now)? + w.jump(now)?)))
            .collect::<Result<Vec<_>, Error>>()?;
        self.settle_edge(&right, launch, sources)
    }

    fn sample_left(
        &mut self,
        time: f64,
        sources: &[(&str, &Waveform)],
    ) -> Result<Point<'a, f64>, Error> {
        let values = |at| {
            sources
                .iter()
                .map(|(name, wave)| Ok((*name, wave.approaching(at)?)))
                .collect::<Result<Vec<_>, Error>>()
        };
        let end = values(time)?;
        // This interval is already bounded by the shortest flight and
        // the next source or incident corner. A new reflection cannot
        // return within it. A feedback loop must not chatter indefinitely.
        for _ in 0..150 {
            if let Some(point) = self.try_step(time, &end, StepMode::Normal)? {
                return Ok(point);
            }
            // Bisect on the original topology. Each probe starts with the
            // same accepted charge, flux, switch memory and incident waves.
            let mut low = self.time();
            let mut high = time;
            for _ in 0..64 {
                let mid = low.midpoint(high);
                if mid <= low || mid >= high {
                    break;
                }
                if self
                    .try_step(mid, &values(mid)?, StepMode::Probe)?
                    .is_some()
                {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            let drives = values(high)?;
            let left = self
                .try_step(high, &drives, StepMode::LeftLimit)?
                .ok_or(Error::NonFinite)?;
            if self.line_jump() {
                // A coincident arrival is settled by launch_waveforms
                // together with any simultaneous source changes.
                return Ok(left);
            }
            let right = self.settle_edge(&drives, false, sources)?;
            if left.switches == right.switches {
                return Err(Error::NoConvergence("line switch crossing".into()));
            }
            if high >= time {
                return Ok(right);
            }
        }
        Err(Error::NoConvergence("line switch chatter".into()))
    }

    /// Advance to an absolute time in seconds, splitting at waveform corners
    /// and restarting the derivative after each corner. At a jump the returned
    /// point is the left limit. Subsequent intervals see the new source.
    /// Use the same sources throughout, or call [`Self::restart`] on changes.
    /// On dispersive lines, detected switch crossings are bisected before
    /// launching the new wave. Choose a maximum step that resolves smooth
    /// waveforms, line delays and successive crossings of each control.
    ///
    /// # Errors
    /// Rejects invalid times, unresolved pulse edges, more than one million
    /// steps or any failed step. The entire advance is atomic.
    pub fn advance_waveforms(
        &mut self,
        until: f64,
        max_step: f64,
        sources: &[(&str, &Waveform)],
    ) -> Result<Point<'a, f64>, Error> {
        check_limits(self.time(), until, max_step)?;
        let mut trial = self.clone();
        let point = trial.advance_fixed(until, max_step, sources, &mut |_, _| Ok(()))?;
        *self = trial;
        Ok(point)
    }

    // The event runner owns this history and discards it on error. Advance
    // in place to avoid cloning all device histories at every sample target.
    pub(crate) fn advance_observed(
        &mut self,
        until: f64,
        max_step: f64,
        sources: &[(&str, &Waveform)],
        accuracy: Option<TransientAccuracy>,
        accept: &mut impl FnMut(f64, &Point<'a, f64>) -> Result<(), Error>,
    ) -> Result<(), Error> {
        check_limits(self.time(), until, max_step)?;
        if let Some(accuracy) = accuracy {
            accuracy.validate()?;
            self.advance_adaptive_observed(until, max_step, sources, accuracy, accept)?;
        } else {
            self.advance_fixed(until, max_step, sources, accept)?;
        }
        Ok(())
    }

    fn advance_fixed(
        &mut self,
        until: f64,
        max_step: f64,
        sources: &[(&str, &Waveform)],
        accept: &mut impl FnMut(f64, &Point<'a, f64>) -> Result<(), Error>,
    ) -> Result<Point<'a, f64>, Error> {
        let mut roundoff = 0.;
        for _ in 0..MAX_STEPS {
            let start = self.time();
            self.launch_waveforms(sources)?;
            let limit = self.startup_limit(max_step);
            let increment = if limit < max_step {
                crate::rlgc::diffusion::report_step(start, until, limit)
            } else {
                max_step - roundoff
            };
            let (target, source_corner) = boundary(start, until, increment, sources)?;
            let (time, corner) = self.waveform_limit(target, source_corner);
            roundoff = if corner {
                0.
            } else {
                (time - start) - increment
            };
            let point = self.sample_left(time, sources)?;
            if corner {
                self.finish_corner(source_corner && time >= target);
            }
            accept(time, &point)?;
            if time >= until {
                return Ok(point);
            }
        }
        Err(Error::InvalidValue("waveform step count".into()))
    }
}
