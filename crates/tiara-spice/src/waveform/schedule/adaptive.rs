//! Step doubling for passive networks. Compare the same physical time
//! starting from the same accepted history. Never extrapolate across a jump.
use super::{Error, MAX_STEPS, Point, Shape, Transient, Waveform, boundary, check_limits};
use std::collections::BTreeMap;

/// Local error controls for transient steps, independent of Newton tolerances.
#[derive(Clone, Copy, Debug)]
pub struct TransientAccuracy {
    /// Relative error as a fraction in (0, 1).
    pub relative: f64,
    /// Absolute node voltage error in volts.
    pub voltage: f64,
    /// Absolute branch current error in amperes.
    pub current: f64,
}

impl Default for TransientAccuracy {
    fn default() -> Self {
        Self {
            relative: 1e-5,
            voltage: 1e-9,
            current: 1e-12,
        }
    }
}

/// A requested output point and the work since the start of this advance.
#[derive(Debug)]
pub struct AdaptivePoint<'a> {
    pub point: Point<'a, f64>,
    /// Both accepted half steps count. Coarse estimates never advance time.
    pub accepted_steps: usize,
    /// Number of discarded full-step versus half-step comparisons.
    pub rejected_trials: usize,
}

impl TransientAccuracy {
    pub(crate) fn validate(self) -> Result<(), Error> {
        if self.relative >= 1.
            || [self.relative, self.voltage, self.current]
                .iter()
                .any(|&v| v <= 0. || !v.is_finite())
        {
            return Err(Error::InvalidValue("transient accuracy".into()));
        }
        Ok(())
    }

    fn difference(self, a: &BTreeMap<&str, f64>, b: &BTreeMap<&str, f64>, absolute: f64) -> f64 {
        a.iter().fold(0_f64, |error, (name, &x)| {
            let y = b[name];
            let scale = x.abs().max(y.abs());
            let limit = self.relative.mul_add(scale, absolute);
            let delta = (x - y).abs();
            let ratio = if delta.is_infinite() && limit.is_infinite() {
                (0.5_f64.mul_add(x, -0.5 * y)).abs()
                    / self.relative.mul_add(0.5 * scale, 0.5 * absolute)
            } else {
                delta / limit
            };
            error.max(ratio)
        })
    }

    fn error(self, coarse: &Point<'_, f64>, fine: &Point<'_, f64>) -> f64 {
        if coarse.switches != fine.switches {
            return f64::INFINITY;
        }
        // No Richardson divisor: startup, short corner steps and growth
        // limits may give different effective orders on these two paths.
        self.difference(&coarse.voltages, &fine.voltages, self.voltage)
            .max(self.difference(&coarse.currents, &fine.currents, self.current))
    }
}

impl Waveform {
    // At a full cycle, even the midpoint can be another zero crossing.
    // Bound the phase advance independently of the estimated local error.
    fn resolution(&self, at: f64) -> f64 {
        if at < self.delay {
            return f64::INFINITY;
        }
        let omega = match self.shape {
            Shape::Sine { tone, damping } => tone.omega.max(damping.abs() * std::f64::consts::TAU),
            Shape::Am { carrier, signal } => carrier.omega + signal.omega,
            Shape::Sffm {
                carrier,
                signal,
                index,
            } => index
                .abs()
                .mul_add(signal.omega, carrier.omega)
                .max(signal.omega),
            Shape::Pulse { .. } | Shape::Pwl(_) => return f64::INFINITY,
        };
        std::f64::consts::FRAC_PI_4 / omega
    }
}

impl<'a> Transient<'_, 'a> {
    fn compare_steps(
        &self,
        middle: f64,
        end: f64,
        sources: &[(&str, &Waveform)],
        accuracy: TransientAccuracy,
    ) -> Result<(Self, [Point<'a, f64>; 2], f64), Error> {
        let coarse = self.clone().step_left(end, sources)?;
        let mut fine = self.clone();
        let midpoint = fine.step_left(middle, sources)?;
        let point = fine.step_left(end, sources)?;
        let error = accuracy.error(&coarse, &point);
        Ok((fine, [midpoint, point], error))
    }

    /// Advance with local voltage and current error control, ending at the
    /// requested time in seconds. As in [`Self::advance_waveforms`], corners
    /// use left limits. The caller must bound the step for line delays and
    /// any fast internal modes. Local tolerances do not bound accumulated error.
    /// A delayed edge one representable instant away is taken in a single
    /// step since no intermediate time exists for error estimation.
    ///
    /// # Errors
    /// Rejects invalid limits, unsolvable steps, exhausted time resolution
    /// or more than one million trials. Failure retains the starting history.
    pub fn advance_adaptive(
        &mut self,
        until: f64,
        max_step: f64,
        sources: &[(&str, &Waveform)],
        accuracy: TransientAccuracy,
    ) -> Result<AdaptivePoint<'a>, Error> {
        check_limits(self.time(), until, max_step)?;
        accuracy.validate()?;
        let mut run = self.clone();
        let result =
            run.advance_adaptive_observed(until, max_step, sources, accuracy, &mut |_, _| Ok(()))?;
        *self = run;
        Ok(result)
    }

    pub(super) fn advance_adaptive_observed(
        &mut self,
        until: f64,
        max_step: f64,
        sources: &[(&str, &Waveform)],
        accuracy: TransientAccuracy,
        accept: &mut impl FnMut(f64, &Point<'a, f64>) -> Result<(), Error>,
    ) -> Result<AdaptivePoint<'a>, Error> {
        let mut limit = max_step;
        // Compensate repeated additions. A spurious final interval only
        // a few ulps long can amplify cancellation in a branch current.
        let mut roundoff = 0.;
        let mut accepted_steps = 0;
        let mut rejected_trials = 0;
        let mut last_failure = None;
        for _ in 0..MAX_STEPS {
            let start = self.time();
            let cap = sources
                .iter()
                .map(|(_, wave)| wave.resolution(start))
                .fold(limit, f64::min);
            let increment = cap - roundoff;
            let (target, source_corner) = boundary(start, until, increment, sources)?;
            let (end, corner) = self.waveform_limit(target, source_corner);
            let restart = source_corner && end >= target;
            let middle = start.midpoint(end);
            if middle <= start || middle >= end {
                // A propagated corner and a requested report can differ
                // by one ulp. There is no representable midpoint. Preserve
                // both limits and never use this interval to set the next step.
                if end > start
                    && (corner || end >= until)
                    && last_failure.is_none()
                    && self.has_dispersion()
                {
                    let point = self.step_left(end, sources)?;
                    accepted_steps += 1;
                    if corner {
                        self.finish_corner(restart);
                    }
                    accept(end, &point)?;
                    if end >= until {
                        return Ok(AdaptivePoint {
                            point,
                            accepted_steps,
                            rejected_trials,
                        });
                    }
                    roundoff = 0.;
                    continue;
                }
                return Err(last_failure
                    .unwrap_or_else(|| Error::InvalidValue("adaptive time resolution".into())));
            }
            match self.compare_steps(middle, end, sources, accuracy) {
                Ok((fine, [midpoint, point], error)) if error <= 1. => {
                    *self = fine;
                    accepted_steps += 2;
                    if corner {
                        self.finish_corner(restart);
                    }
                    // Both half steps have passed the same error test. Never
                    // notify observers of the coarse solve or rejected trials.
                    accept(middle, &midpoint)?;
                    accept(end, &point)?;
                    if end >= until {
                        return Ok(AdaptivePoint {
                            point,
                            accepted_steps,
                            rejected_trials,
                        });
                    }
                    last_failure = None;
                    roundoff = if corner {
                        0.
                    } else {
                        (end - start) - increment
                    };
                    // A few ulps between two propagated events reflect the
                    // spacing of the clock. Do not spend the next hundred
                    // steps growing back from the clock resolution.
                    let clock_gap =
                        self.has_dispersion() && end - start <= 16. * f64::EPSILON * end;
                    let accepted = if corner && !clock_gap {
                        end - start
                    } else {
                        cap
                    };
                    // The preceding accepted interval is one half step.
                    // Growth by 1.2 keeps the new full Gear trial below
                    // the BDF2 ratio limit (2.4 < 1 + sqrt(2)). Doubling
                    // here repeatedly drops the coarse trial to Euler.
                    limit = if error < 0.25 {
                        (accepted * 1.2).min(max_step)
                    } else {
                        accepted
                    };
                }
                failed => {
                    match failed {
                        Err(why @ Error::NoConvergence(_)) => last_failure = Some(why),
                        Err(other) => return Err(other),
                        Ok(_) => last_failure = None,
                    }
                    rejected_trials += 1;
                    roundoff = 0.;
                    limit = middle - start;
                }
            }
        }
        Err(last_failure.unwrap_or_else(|| Error::InvalidValue("adaptive trial count".into())))
    }
}
