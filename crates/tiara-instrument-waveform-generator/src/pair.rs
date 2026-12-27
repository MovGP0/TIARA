//! Operations on the pair of generator channels. All public transitions
//! validate the complete next state before touching either live output.
use crate::{Axis, Generator, Integral, Relation, Run, Settings, Track};

impl Generator {
    /// Apply or disable one relation. CH1 is the base on activation; a
    /// subsequent parameter edit can originate on either channel.
    ///
    /// # Errors
    /// Refuses stale times, tracking, locked edits and infeasible relations.
    pub fn couple(&mut self, axis: Axis, relation: Relation, at_ps: u64) -> Result<(), String> {
        self.check_time(at_ps)?;
        let mut next = self.settings.clone();
        next.set_relation(axis, relation)?;
        self.install(next, at_ps)
    }

    /// Keep a normal or inverted CH2 synchronized to CH1. Switching back
    /// to independent control leaves the copied parameters in place.
    ///
    /// # Errors
    /// Refuses stale times and simultaneous tracking and coupling.
    pub fn track(&mut self, mode: Track, at_ps: u64) -> Result<(), String> {
        self.check_time(at_ps)?;
        let mut next = self.settings.clone();
        next.track = mode;
        if mode != Track::Off {
            next.channels[1] = next.channels[0].clone();
        }
        self.install(next, at_ps)
    }

    /// Copy the complete settings, including arbitrary data. Neither
    /// enable changes. The destination starts a fresh, untriggered run.
    ///
    /// # Errors
    /// Refuses invalid channels or timestamps and copying while linked.
    pub fn copy_channel(&mut self, from: usize, at_ps: u64) -> Result<(), String> {
        self.check_time(at_ps)?;
        if self.settings.track != Track::Off || self.settings.coupling.active() {
            return Err("Disable tracking and coupling before copying a channel".into());
        }
        let source = self
            .settings
            .channels
            .get(from)
            .ok_or("Unknown generator channel")?;
        let target = 1 - from;
        let mut next = self.settings.clone();
        next.channels[target] = source.clone();
        self.install(next, at_ps)?;
        self.origins[target] = at_ps;
        self.runs[target] = Run::RESET;
        Ok(())
    }

    pub(crate) fn install(&mut self, mut settings: Settings, at_ps: u64) -> Result<(), String> {
        self.reconcile_sync(&mut settings)?;
        settings.validate()?;
        let mut align = settings.coupling.phase.enabled && !self.settings.coupling.phase.enabled;
        for (i, channel) in settings.channels.iter().enumerate() {
            let previous = &self.settings.channels[i];
            let timing = channel.timing_changed(previous);
            if timing {
                self.origins[i] = at_ps;
                self.runs[i] = Run::RESET;
            }
            if settings.coupling.phase.enabled
                && (timing || channel.phase_degrees.to_bits() != previous.phase_degrees.to_bits())
            {
                align = true;
            }
            if channel != previous {
                self.integrals[i] = Integral::new(channel);
            }
        }
        if align
            || (settings.track != Track::Off
                && self.settings.track == Track::Off
                && !self.enabled[0])
        {
            self.origins = [at_ps; 2];
            self.runs = [Run::RESET; 2];
        }
        self.settings = settings;
        self.follow_run();
        self.configured = true;
        self.last_change = at_ps;
        Ok(())
    }

    pub(crate) fn follow_run(&mut self) {
        if self.settings.track != Track::Off {
            self.origins[1] = self.origins[0];
            self.runs[1] = self.runs[0];
        }
    }

    /// Enabling the second member must join the running clock, and
    /// disabling either member must leave the other one untouched.
    pub(crate) fn switch(&mut self, i: usize, enabled: bool, at_ps: u64) {
        if self.enabled[i] == enabled {
            return;
        }
        self.enabled[i] = enabled;
        self.configured = true;
        if self.settings.track != Track::Off || self.settings.coupling.phase.enabled {
            if !self.enabled[1 - i] {
                self.origins = [at_ps; 2];
                self.runs = [Run::RESET; 2];
            }
        } else {
            self.origins[i] = at_ps;
            self.runs[i] = Run::RESET;
        }
    }

    pub(crate) fn inverted(&self, i: usize) -> bool {
        i == 1 && self.settings.track == Track::Invert
    }
}
