//! Independent rear LF output. The matched load sees the programmed peak
//! (or signed DC voltage), the same 50 Ω source convention as the RF port.
use super::{Connection, Generator, Port, TAU, Wave, phase, ticks};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct LowFrequency {
    pub waveform: Wave,
    pub frequency_hz: f64,
    pub volts: f64,
}

impl Default for LowFrequency {
    fn default() -> Self {
        Self {
            waveform: Wave::Sine,
            frequency_hz: 1000.,
            volts: 1.,
        }
    }
}

impl LowFrequency {
    pub(super) fn validate(self) -> Result<(), String> {
        let max = match self.waveform {
            Wave::Sine => 200_000.,
            Wave::Square => 20_000.,
        };
        let min = if self.frequency_hz == 0. { -3. } else { 0. };
        if !(0.0..=max).contains(&self.frequency_hz) || !(min..=3.0).contains(&self.volts) {
            return Err("LF requires sine up to 200 kHz or square up to 20 kHz and 0–3 V peak, or −3 to +3 V at 0 Hz.".into());
        }
        Ok(())
    }

    pub(super) fn voltage(self, elapsed: u64) -> f64 {
        if self.frequency_hz == 0. {
            return self.volts;
        }
        let turns = phase(self.frequency_hz, ticks(elapsed));
        let sample = match self.waveform {
            Wave::Sine => (TAU * turns).sin(),
            Wave::Square if turns.rem_euclid(1.) < 0.5 => 1.,
            Wave::Square => -1.,
        };
        self.volts * sample
    }
}

impl Generator {
    /// Rewiring the LF connector disarms only that output.
    ///
    /// # Errors
    /// LF must use channel two on this generator.
    pub fn reconnect_lf(&mut self, connection: Connection) -> Result<(), String> {
        let channel = connection.channel();
        if channel.instrument != self.connection.channel().instrument
            || channel.channel != 2
            || !matches!(connection.port(), Port::Terminals(_))
        {
            return Err("Use channel 2 on this RF generator for LF output.".into());
        }
        if self.lf_connection.as_ref() != Some(&connection) {
            self.lf_connection = Some(connection);
            self.lf_enabled = false;
        }
        Ok(())
    }

    /// # Errors
    /// Enabling requires two distinct connected terminals and a current clock tick.
    pub fn set_lf_enabled(&mut self, enabled: bool, at_ps: u64) -> Result<(), String> {
        self.elapsed_ps(at_ps)?;
        if enabled
            && !matches!(self.lf_connection.as_ref().map(Connection::port),Some(Port::Terminals([Some(a),Some(b)])) if a!=b)
        {
            return Err("Connect both LF terminals to distinct nodes before enabling.".into());
        }
        if enabled != self.lf_enabled {
            self.lf_enabled = enabled;
            self.lf_origin = at_ps;
        }
        self.changed = at_ps;
        Ok(())
    }

    #[must_use]
    pub const fn lf_enabled(&self) -> bool {
        self.lf_enabled
    }

    #[must_use]
    pub const fn driving(&self) -> bool {
        self.enabled || self.lf_enabled
    }

    /// Lowest active AC rate for an instrument sampling a full cycle.
    ///
    /// # Errors
    /// Rejects stale simulation time.
    pub fn lowest_hz(&self, at_ps: u64) -> Result<Option<f64>, String> {
        let rf = self.enabled.then(|| self.frequency_hz(at_ps)).transpose()?;
        let lf = self.settings.lf.frequency_hz;
        Ok(if self.lf_enabled && lf > 0. {
            Some(rf.map_or(lf, |f| f.min(lf)))
        } else {
            rf
        })
    }
}
