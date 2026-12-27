//! DG1000Z User's Guide pp. 2-84–2-87. This is the rear-panel output,
//! independent of the front-panel Align Phase command and output inversion.
use crate::{
    BurstKind, Channel, Connection, Generator, Mode, Port, Run, Settings, Shape, Source, Trigger,
    timing::{interval_index, reached},
};
use serde::{Deserialize, Serialize};

/// Preferences for one 0/5 V sync output. A disabled output drives low.
/// When a shared connector is being used as an input it has no driver.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct SyncOutput {
    pub enabled: bool,
    pub inverted: bool,
    pub delay_seconds: f64,
}

impl Default for SyncOutput {
    fn default() -> Self {
        Self {
            enabled: true,
            inverted: false,
            delay_seconds: 0.,
        }
    }
}

impl SyncOutput {
    pub(crate) fn validate(self, wave: &Channel) -> Result<(), String> {
        if self.delay_seconds != 0.
            && (!wave.sync_delay_allowed()
                || !(0.0..=wave.fundamental_hz().unwrap_or_default().recip())
                    .contains(&self.delay_seconds))
        {
            return Err(
                "Sync delay must be zero outside continuous mode and at most one carrier period"
                    .into(),
            );
        }
        Ok(())
    }
}

impl Channel {
    /// Whether this waveform leaves the shared sync/trigger connector free.
    /// The counter can additionally reserve the second channel's connector.
    #[must_use]
    pub const fn sync_available(&self) -> bool {
        if matches!(self.shape, Shape::Noise | Shape::Dc) {
            return false;
        }
        match self.mode {
            Mode::Continuous => true,
            Mode::Modulation => matches!(self.modulation.source, Source::Internal),
            Mode::Sweep => !matches!(self.sweep.trigger, Trigger::External),
            Mode::Burst => {
                !matches!(self.burst.trigger, Trigger::External)
                    && !matches!(self.burst.kind, BurstKind::Gated)
            }
        }
    }

    /// Sync delay applies only to a continuous periodic waveform.
    #[must_use]
    pub const fn sync_delay_allowed(&self) -> bool {
        matches!(self.mode, Mode::Continuous) && self.sync_available()
    }
}

impl Generator {
    /// Bind the two optional sync terminal pairs, including open pairs on
    /// older schematics. Missing or shorted leads do not form an output.
    ///
    /// # Errors
    /// Rejects foreign instruments, swapped IDs and non-terminal connections.
    pub fn connect_sync(&mut self, connections: [Connection; 2]) -> Result<(), String> {
        let instrument = self.connections[0].channel().instrument;
        for (port, i) in connections.iter().zip(4..=5) {
            if port.channel().instrument != instrument
                || port.channel().channel != i
                || !matches!(port.port(), Port::Terminals(_))
            {
                return Err("Sync outputs require terminal pairs 4 and 5 on this generator".into());
            }
        }
        self.sync_connections = connections.map(|port| {
            matches!(port.port(),Port::Terminals([Some(a),Some(b)]) if a!=b).then_some(port)
        });
        Ok(())
    }

    /// Physical wiring, regardless of the current role of each connector.
    #[must_use]
    pub const fn sync_connected(&self) -> [bool; 2] {
        [
            self.sync_connections[0].is_some(),
            self.sync_connections[1].is_some(),
        ]
    }

    /// Includes both waveform restrictions and the counter's use of CH2.
    #[must_use]
    pub const fn sync_available(&self) -> [bool; 2] {
        [
            self.settings.channels[0].sync_available(),
            !self.counter_enabled && self.settings.channels[1].sync_available(),
        ]
    }

    /// Update the shared-connector role without changing any saved preference.
    pub const fn set_counter_enabled(&mut self, enabled: bool) {
        self.counter_enabled = enabled;
    }

    /// Set polarity, delay and output state without restarting the waveform.
    ///
    /// # Errors
    /// Rejects unknown channels, unavailable enables and invalid delays.
    pub fn set_sync_output(&mut self, channel: usize, output: SyncOutput) -> Result<(), String> {
        let wave = self
            .settings
            .channels
            .get(channel)
            .ok_or("Unknown generator channel")?;
        if output.enabled && !self.sync_available()[channel] {
            return Err("This waveform or the counter reserves the sync connector".into());
        }
        output.validate(wave)?;
        self.settings.sync_outputs[channel] = output;
        Ok(())
    }

    /// Preserve remembered enables in modes that use the connector as an
    /// input. Only clear a delay invalidated by a new carrier, never a new
    /// out-of-range value supplied by the caller.
    pub(crate) fn reconcile_sync(&self, next: &mut Settings) -> Result<(), String> {
        if !self.configured {
            return Ok(());
        }
        for (i, wave) in next.channels.iter().enumerate() {
            let output = &mut next.sync_outputs[i];
            let old = self.settings.sync_outputs[i];
            if output.enabled
                && !old.enabled
                && (!wave.sync_available() || i == 1 && self.counter_enabled)
            {
                return Err("This waveform or the counter reserves the sync connector".into());
            }
            if output.delay_seconds.to_bits() == old.delay_seconds.to_bits()
                && wave.timing_changed(&self.settings.channels[i])
                && output.validate(wave).is_err()
            {
                output.delay_seconds = 0.;
            }
        }
        Ok(())
    }

    pub(crate) fn sync_clock(&self, i: usize) -> Option<SyncClock> {
        let output = self.settings.sync_outputs[i];
        if !self.enabled[i]
            || self.sync_connections[i].is_none()
            || !self.sync_available()[i]
            || !output.enabled
        {
            return None;
        }
        self.settings.channels[i].clock(output, self.runs[i])
    }

    pub(crate) fn sync_drive(&self, i: usize, elapsed: f64) -> Option<(&Connection, f64)> {
        let port = self.sync_connections[i].as_ref()?;
        if !self.enabled[i] || !self.sync_available()[i] {
            return None;
        }
        let output = self.settings.sync_outputs[i];
        let high = self.sync_clock(i).is_some_and(|clock| clock.high(elapsed));
        let volts = if output.enabled && (high != output.inverted) {
            5.
        } else {
            0.
        };
        Some((port, volts))
    }
}

/// One rectangular train, possibly a single envelope. The first rising
/// edge may precede the origin when a phased waveform begins mid-cycle.
#[derive(Clone, Copy, Debug)]
pub struct SyncClock {
    pub start: f64,
    pub rise: f64,
    pub width: f64,
    pub period: Option<f64>,
}

impl SyncClock {
    pub fn high(self, t: f64) -> bool {
        if !reached(t, self.start) || self.width <= 0. {
            return false;
        }
        let rise = self.period.map_or(self.rise, |p| {
            if reached(t, self.rise) {
                interval_index(t, self.rise, p).mul_add(p, self.rise)
            } else {
                self.rise - p
            }
        });
        reached(t, rise) && !reached(t, rise + self.width)
    }
}

impl Channel {
    fn clock(&self, output: SyncOutput, run: Run) -> Option<SyncClock> {
        if !run.started(self) {
            return None;
        }
        match self.mode {
            Mode::Continuous => {
                self.carrier_clock(output.delay_seconds, output.delay_seconds == 0.)
            }
            Mode::Modulation => {
                let period = self.modulation.active_rate_hz().recip();
                Some(SyncClock {
                    start: 0.,
                    rise: 0.,
                    width: period / 2.,
                    period: Some(period),
                })
            }
            Mode::Sweep => {
                let total = self.sweep_period();
                // The electrical sync output uses half the entire repeat
                // without Mark (p. 2-86), including holds and return.
                let width = self
                    .sweep
                    .marker_hz
                    .map_or(total / 2., |_| self.marker_seconds());
                Some(SyncClock {
                    start: 0.,
                    rise: 0.,
                    width,
                    period: (self.sweep.trigger == Trigger::Internal).then_some(total),
                })
            }
            Mode::Burst => {
                let start = self.burst.delay_seconds;
                match self.burst.kind {
                    BurstKind::Gated => None,
                    BurstKind::Infinite => self.carrier_clock(start, true),
                    BurstKind::Finite => Some(SyncClock {
                        start,
                        rise: start,
                        width: f64::from(self.burst_cycles) / self.frequency_hz,
                        period: (self.burst.trigger == Trigger::Internal)
                            .then_some(self.burst_period_seconds),
                    }),
                }
            }
        }
    }

    fn carrier_clock(&self, start: f64, undelayed: bool) -> Option<SyncClock> {
        let hz = self.fundamental_hz()?;
        let period = hz.recip();
        // On this model all basic carriers are below the 30 MHz threshold
        // for the high-frequency divider. Beyond 100 kHz undelayed basic
        // outputs track the portion above offset, independent of polarity.
        let (offset, width) = if hz > 100_000. && undelayed {
            match self.shape {
                Shape::Square => (0., self.width_seconds()),
                Shape::Pulse => (0.625 * self.rise_seconds, self.width_seconds()),
                Shape::Ramp => (self.duty_percent * period / 200., period / 2.),
                _ => (0., period / 2.),
            }
        } else {
            (0., period / 2.)
        };
        let phase = (self.phase_degrees / 360.).rem_euclid(1.);
        // Keep the crossing in its own period. Reducing a very small
        // positive delay modulo a negative cycle loses tick precision.
        let relative = (-phase).mul_add(period, offset);
        Some(SyncClock {
            start,
            rise: start + relative,
            width,
            period: Some(period),
        })
    }
}
