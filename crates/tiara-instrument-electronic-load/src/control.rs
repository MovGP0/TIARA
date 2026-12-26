//! Clocked operations are independent of solver iteration count.
use super::{
    Load, Mode, Operating, ProgramState, Reading, Settings, State, TestState, Trigger, diagnostic,
};
use tiara_simulation::instrument::{ChannelId, TerminalReading, dc_time::picoseconds};

#[derive(Clone, Copy, Debug, Default)]
pub struct Ramp {
    from: f64,
    start: Option<u64>,
}

impl Ramp {
    fn end(&self, settings: &Settings) -> Option<u64> {
        let start = self.start?;
        let seconds = (settings.amperes - self.from) / settings.static_slew?;
        let duration = picoseconds(seconds).ok()?;
        Some(start + duration)
    }

    fn current(&mut self, settings: &Settings, tick: u64) -> f64 {
        let start = *self.start.get_or_insert(tick);
        let Some(end) = self.end(settings) else {
            return settings.amperes;
        };
        if tick >= end {
            return settings.amperes;
        }
        #[allow(clippy::cast_precision_loss)]
        let fraction = (tick - start) as f64 / (end - start) as f64;
        (settings.amperes - self.from).mul_add(fraction, self.from)
    }
}

impl Load {
    #[must_use]
    pub const fn program(&self) -> ProgramState {
        self.runtime.state()
    }

    #[must_use]
    pub const fn test(&self) -> TestState {
        self.test
    }

    /// # Errors
    /// The input must be connected and the selected program must accept the event.
    pub fn trigger(&mut self, source: Trigger) -> Result<(), String> {
        if !self.connected() {
            if self.settings.program.list.is_none() {
                return Err("Turn on the load before triggering a transient".into());
            }
            // An invalid trigger must never energize a disabled or disconnected input.
            let mut next = self.clone();
            next.set_all(true)?;
            if !next.connected() {
                return Err("Connect both load terminals before triggering".into());
            }
            next.runtime.trigger(&next.settings, source)?;
            *self = next;
            return Ok(());
        }
        self.runtime.trigger(&self.settings, source)
    }

    pub(super) fn retarget(&mut self, settings: &Settings) {
        if self.settings.mode == settings.mode {
            if self.reading.state != State::Waiting {
                self.ramp = Ramp {
                    from: self.reading.amperes.max(0.0),
                    start: self.last_ps.filter(|_| self.gate_open),
                };
            }
            self.reading = Reading::idle(State::Waiting);
            self.shunt = None;
            self.open_volts = None;
            self.last_current = None;
        } else {
            self.restart(State::Waiting);
        }
    }

    /// First required sample at or after `start`, including intermediate
    /// samples of a positive CC step. Other devices can request earlier ticks.
    #[must_use]
    pub fn next_event(&self, start: u64) -> Option<u64> {
        if !self.connected() {
            return None;
        }
        if self.settings.programmed() {
            return self.runtime.next_event(&self.settings, start);
        }
        if let Some(test) = self.settings.test {
            if self.reading.state == State::Waiting {
                return Some(start);
            }
            return test.next_event(&self.test, start.saturating_sub(1));
        }
        if self.settings.mode != Mode::Cc || self.settings.static_slew.is_none() {
            return None;
        }
        if self.ramp.start.is_none() {
            return (self.reading.state == State::Waiting).then_some(start);
        }
        let origin = self.ramp.start?;
        let end = self.ramp.end(&self.settings)?;
        if end < start || end == origin {
            return None;
        }
        let step = (end - origin).div_ceil(10);
        let index = start.saturating_sub(origin).div_ceil(step);
        Some((origin + step * index).min(end))
    }

    pub(super) fn operating(&mut self, at_ps: u64, open: f64) -> Result<Option<Operating>, String> {
        let settings = &self.settings;
        if !settings.gated() {
            self.gate_open = true;
        } else if self.last_ps != Some(at_ps) || self.open_volts.is_none() {
            self.gate_open = if self.gate_open {
                // A running battery or protection test must see the falling
                // sample before Von can pause it, even after a complete collapse.
                settings.von_latch || settings.test.is_some() || open >= settings.von_volts
            } else {
                open > settings.von_volts
            };
        }
        let idle = Operating {
            mode: Mode::Cc,
            value: 0.0,
        };
        if !self.gate_open {
            self.ramp = Ramp::default();
            return Ok(Some(idle));
        }
        if let Some(test) = settings.test {
            return Ok(Some(
                test.point(&self.test, at_ps, settings.range)
                    .unwrap_or(idle),
            ));
        }
        if settings.programmed() {
            let demand = self.runtime.point(settings, at_ps)?;
            if demand.is_none() {
                self.restart(State::Off);
            }
            return Ok(demand);
        }
        let value = if settings.mode == Mode::Cc {
            self.ramp.current(settings, at_ps)
        } else {
            settings.value()
        };
        Ok(Some(Operating {
            mode: settings.mode,
            value,
        }))
    }

    /// Capture the last terminal values immediately before a simulated
    /// source disconnects. Use them only if this input actually collapses
    /// on the same tick. The display and battery still see the settled point.
    pub fn source_shutdown(
        &mut self,
        tick: u64,
        terminal: impl Fn(ChannelId) -> Option<TerminalReading>,
    ) {
        // An inactive or unwired load may have no sample at this tick.
        let Ok(feedback) = self.feedback(terminal) else {
            return;
        };
        let sample = feedback.measured();
        if sample.volts > 0.0 && sample.amperes > 0.0 && (sample.volts * sample.amperes).is_finite()
        {
            self.shutdown = Some((tick, sample));
        }
    }

    fn diagnostic_sample(&self, tick: u64) -> Reading {
        if let Some((at, sample)) = self.shutdown
            && tick == at
            && self.reading.volts.abs() <= 1e-10
            && matches!(
                self.settings.test,
                Some(diagnostic::Test::Ocp(_) | diagnostic::Test::Opp(_))
            )
        {
            return Reading {
                amperes: sample.amperes,
                watts: sample.volts * sample.amperes,
                ..self.reading
            };
        }
        self.reading
    }

    /// Commit only after every regulator has settled. Returns true when
    /// a test transition or a falling voltage requires a new operating point.
    pub fn commit(&mut self) -> bool {
        let Some(tick) = self.last_ps else {
            return false;
        };
        if !self.connected() || self.reading.state == State::Waiting {
            return false;
        }
        if !self.gate_open {
            if self.settings.test.is_some() {
                self.test.pause(tick);
            }
            return false;
        }
        if let Some(test) = self.settings.test {
            let sample = self.diagnostic_sample(tick);
            match test.settle(&mut self.test, tick, sample, self.settings.range) {
                diagnostic::Action::Continue => (),
                diagnostic::Action::Retry => return true,
                diagnostic::Action::Disable => {
                    self.reading = Reading::idle(State::Off);
                    self.shunt = None;
                    self.gate_open = false;
                    return true;
                }
            }
        }
        // Check the loaded voltage, too. Keep this tick inhibited so a
        // recovering open-circuit voltage cannot cause an endless re-solve.
        if self.settings.gated()
            && !self.settings.von_latch
            && self.reading.volts < self.settings.von_volts
        {
            self.gate_open = false;
            if self.settings.test.is_some() {
                self.test.pause(tick);
            }
            self.ramp = Ramp::default();
            self.shunt = None;
            return true;
        }
        false
    }
}
