//! Force and sense pairs share a solver tick. Only the force pair draws current.
use super::{
    ChannelId, Connection, Load, MIN_OHMS, Mode, Operating, Port, Reading, Settings, State,
    TerminalReading, Trip,
};

#[derive(Debug, Clone, Copy)]
pub struct Feedback {
    local: TerminalReading,
    pub volts: f64,
}

impl Feedback {
    pub fn drop_volts(self) -> f64 {
        self.volts - self.local.volts
    }

    pub(super) const fn measured(self) -> TerminalReading {
        TerminalReading {
            volts: self.volts,
            ..self.local
        }
    }

    pub fn reading(
        self,
        settings: &Settings,
        state: State,
        ceiling: f64,
    ) -> Result<Reading, String> {
        let mut reading = Reading::from_terminal(self.measured(), settings, state, ceiling)?;
        // The sense voltage cannot mask a reversed or overvoltage power input.
        if self.local.volts < -1e-10 {
            reading.trip = Some(Trip::Reverse);
            reading.state = State::Tripped;
        } else if self.local.volts > 150. + 1e-10 {
            reading.trip = Some(Trip::Ovp);
            reading.state = State::Tripped;
        }
        Ok(reading)
    }

    fn resistance(self, open: f64, volts: f64) -> f64 {
        if self.local.amperes > 0. {
            ((open - volts) / self.local.amperes).max(0.)
        } else {
            0.
        }
    }
}

impl Load {
    /// Connect a separate nonloading voltage channel. Rewiring de-energizes the input.
    ///
    /// # Errors
    /// The pair must belong to this instrument and be distinct from the power channel.
    pub fn set_sense(&mut self, sense: Connection) -> Result<(), String> {
        let id = self.connections[0].channel();
        if sense.channel().instrument != id.instrument
            || sense.channel() == id
            || !matches!(sense.port(), Port::Terminals(_))
        {
            return Err("Use a separate voltage channel on this load for remote sense".into());
        }
        if self.sense.as_ref() != Some(&sense) {
            self.set_all(false)?;
            self.sense = Some(sense);
        }
        Ok(())
    }

    pub(super) fn sense_connection(&self) -> Result<&Connection, String> {
        self.sense
            .as_ref()
            .filter(|c| matches!(c.port(),Port::Terminals([Some(a),Some(b)]) if a!=b))
            .ok_or_else(|| "Connect S+ and S− to distinct source terminals for remote sense".into())
    }

    pub(super) fn feedback(
        &self,
        terminal: impl Fn(ChannelId) -> Option<TerminalReading>,
    ) -> Result<Feedback, String> {
        let local =
            terminal(self.connections[0].channel()).ok_or("Missing load terminal feedback")?;
        if !local.volts.is_finite() {
            return Err("Invalid load voltage".into());
        }
        let volts = if self.settings.remote_sense {
            terminal(self.sense_connection()?.channel())
                .ok_or("Missing remote sense feedback")?
                .volts
        } else {
            local.volts
        };
        Ok(Feedback { local, volts })
    }

    #[must_use]
    pub const fn shorted(&self) -> bool {
        self.short
    }

    /// # Errors
    /// Only a connected, enabled static load can be shorted.
    pub fn set_short(&mut self, enabled: bool) -> Result<(), String> {
        if enabled
            && (!self.connected() || self.settings.programmed() || self.settings.test.is_some())
        {
            return Err("Enable a connected static load before using Short".into());
        }
        if self.short != enabled {
            self.short = enabled;
            self.shunt = None;
            self.last_current = None;
            self.open_volts = None;
            self.reading = Reading::idle(State::Waiting);
        }
        Ok(())
    }

    /// Store the final sample after all parallel control loops have settled.
    pub fn capture(&mut self, tick: u64) {
        self.waveform.observe(tick, self.reading);
    }
}

impl Operating {
    /// Solve the requested current at the sensed reference plane. Convert
    /// that current to a physical shunt using the local voltage and source
    /// resistance, which also include the drops across the two power leads.
    pub(super) fn target(
        self,
        source: Feedback,
        sample: Feedback,
        short: bool,
    ) -> (Option<f64>, State) {
        let open = source.volts;
        let local = source.local.volts;
        if local <= 0. || open <= 0. {
            return (None, State::Limited);
        }
        let r = sample.resistance(open, sample.volts);
        let wire_and_source = sample.resistance(local, sample.local.volts);
        let (requested, state) = if short {
            (44.0, State::Short)
        } else {
            match self.mode {
                Mode::Cc => (self.value, State::Cc),
                Mode::Cr => (open / (self.value + r), State::Cr),
                Mode::Cv if open <= self.value => return (None, State::Limited),
                Mode::Cv => ((open - self.value) / r, State::Cv),
                Mode::Cp => {
                    // Use the stable, high-voltage root of I(E - IR) = P.
                    let discriminant = open.mul_add(open, -4. * r * self.value);
                    if discriminant < 0. {
                        (open / (2. * r), State::Limited)
                    } else {
                        (2. * self.value / (open + discriminant.sqrt()), State::Cp)
                    }
                }
            }
        };
        if requested <= 0. {
            return (None, state);
        }
        let current = requested
            .min(local / (wire_and_source + MIN_OHMS))
            .min(if short { 44. } else { 40. });
        let state = if requested > current && !short {
            State::Limited
        } else {
            state
        };
        let ohms = (local / current - wire_and_source).max(MIN_OHMS);
        (ohms.is_finite().then_some(ohms), state)
    }
}
