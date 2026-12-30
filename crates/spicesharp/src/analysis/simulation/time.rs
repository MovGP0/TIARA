use super::{Circuit, Dispatch, Error, EventKind, Point};
use crate::{Integration, TransientAccuracy, Waveform};

/// An independent list of target times in seconds. Its index in
/// [`TimeSweep::samplers`] identifies the observer in each sample.
#[derive(Clone, Copy, Debug)]
pub struct Sampler<'s> {
    /// Finite, nondecreasing times. Targets beyond the endpoint tolerance are ignored.
    pub times: &'s [f64],
    /// Targets closer than this interval to an accepted time coalesce.
    pub min_delta: f64,
}

impl<'s> Sampler<'s> {
    /// Use the upstream default tolerance of one picosecond.
    #[must_use]
    pub const fn new(times: &'s [f64]) -> Self {
        Self {
            times,
            min_delta: 1e-12,
        }
    }

    fn validate(self) -> Result<(), Error> {
        if !self.min_delta.is_finite() || self.min_delta <= 0. {
            return Err(Error::InvalidValue("sampler minimum interval".into()));
        }
        if self.times.iter().any(|t| !t.is_finite()) || self.times.windows(2).any(|p| p[0] > p[1]) {
            return Err(Error::InvalidValue("sampler times".into()));
        }
        Ok(())
    }

    fn reset(mut self) -> Self {
        let start = self.times.partition_point(|&t| t < -self.min_delta);
        self.times = &self.times[start..];
        self
    }

    // Consume every coincident target, even when adding min_delta to a
    // large timestamp would round back to that same timestamp.
    fn due(&mut self, time: f64) -> bool {
        let mut matched = false;
        while let Some((&target, remaining)) = self.times.split_first() {
            if target - time >= self.min_delta {
                break;
            }
            matched = true;
            self.times = remaining;
        }
        matched
    }
}

/// Transient analysis starting at the DC solution of the sources at time zero.
///
/// Time quantities are in seconds. All accepted steps use the same waveform
/// corners and left limits as [`crate::Transient::advance_waveforms`].
#[derive(Clone, Copy, Debug)]
pub struct TimeSweep<'s> {
    pub method: Integration,
    /// Earliest regular transient export. Does not gate the OP or samplers.
    pub start: f64,
    pub stop: f64,
    pub max_step: f64,
    /// Enable adaptive stepping. Accepted half steps are exported in order.
    pub accuracy: Option<TransientAccuracy>,
    pub sources: &'s [(&'s str, &'s Waveform)],
    pub samplers: &'s [Sampler<'s>],
}

impl TimeSweep<'_> {
    /// Fixed maximum step, nominal circuit sources and exports from zero.
    #[must_use]
    pub const fn new(method: Integration, stop: f64, max_step: f64) -> Self {
        Self {
            method,
            start: 0.,
            stop,
            max_step,
            accuracy: None,
            sources: &[],
            samplers: &[],
        }
    }

    pub(super) fn validate(&self) -> Result<(), Error> {
        self.method.validate()?;
        if !self.stop.is_finite()
            || !(0. ..=self.stop).contains(&self.start)
            || !self.max_step.is_finite()
            || self.max_step <= 0.
        {
            return Err(Error::InvalidValue("transient schedule".into()));
        }
        if let Some(accuracy) = self.accuracy {
            accuracy.validate()?;
        }
        for sampler in self.samplers {
            sampler.validate()?;
        }
        Ok(())
    }

    pub(super) fn initial_drives(&self) -> Result<Vec<(&str, f64)>, Error> {
        self.sources
            .iter()
            .map(|&(name, wave)| Ok((name, wave.at(0.)?)))
            .collect()
    }

    pub(super) fn execute<'a>(
        &self,
        circuit: &Circuit<'a>,
        events: &mut Dispatch<'_, '_, 'a>,
    ) -> Result<(), Error> {
        let (mut run, initial) = circuit.transient_bias(self.method, &self.initial_drives()?)?;
        events.emit(EventKind::OperatingPoint(&initial))?;
        let mut cursors: Vec<_> = self.samplers.iter().copied().map(Sampler::reset).collect();
        let mut accept = |cursors: &mut [Sampler<'_>], time: f64, point: &Point<'a, f64>| {
            for (sampler, cursor) in cursors.iter_mut().enumerate() {
                if cursor.due(time) {
                    events.emit(EventKind::Sample {
                        sampler,
                        time,
                        point,
                    })?;
                }
            }
            if time >= self.start {
                events.emit(EventKind::Transient { time, point })?;
            }
            Ok(())
        };
        accept(&mut cursors, 0., &initial)?;
        loop {
            if run.time() >= self.stop {
                return Ok(());
            }
            let until = cursors
                .iter()
                .filter_map(|s| s.times.first().copied())
                .fold(self.stop, f64::min);
            run.advance_observed(
                until,
                self.max_step,
                self.sources,
                self.accuracy,
                &mut |time, point| accept(&mut cursors, time, point),
            )?;
        }
    }
}
