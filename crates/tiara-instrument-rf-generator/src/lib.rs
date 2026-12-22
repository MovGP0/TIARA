//! Synthesized RF source based on the [DSG815](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/rf-signal-generators/DSG800_UserGuide_EN.pdf#page=95).
//!
//! The dBm setting specifies unmodulated power into 50 ohms. The model
//! represents that source with a Norton pair. A sweep runs once and holds
//! its stop frequency. Modulation and RF output are independent switches.

use serde::{Deserialize, Serialize};
use std::f64::consts::{SQRT_2, TAU};
use tiara_simulation::instrument::{ChannelId, Connection, DcDrive, DcElement, LAST_TICK, Port};

pub const OUTPUT_OHMS: f64 = 50.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Modulation {
    Am,
    Fm,
    Pm,
    Pulse,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Settings {
    pub frequency_hz: f64,
    pub level_dbm: f64,
    pub modulation: Modulation,
    pub modulation_enabled: bool,
    pub modulation_hz: f64,
    pub depth_percent: f64,
    pub deviation_hz: f64,
    pub phase_degrees: f64,
    pub sweep: bool,
    pub stop_hz: f64,
    pub sweep_seconds: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            frequency_hz: 1e6,
            level_dbm: -10.0,
            modulation: Modulation::Am,
            modulation_enabled: false,
            modulation_hz: 10e3,
            depth_percent: 50.0,
            deviation_hz: 5000.0,
            phase_degrees: 90.0,
            sweep: false,
            stop_hz: 2e6,
            sweep_seconds: 0.01,
        }
    }
}

// A GHz carrier can accumulate trillions of whole cycles. Recover the low
// part of Hz × ps and subtract whole cycles before converting to turns.
fn phase(hz: f64, ps: f64) -> f64 {
    let product = hz * ps;
    let error = hz.mul_add(ps, -product);
    let whole = (product / 1e12).round();
    ((-whole).mul_add(1e12, product) + error) / 1e12
}

impl Settings {
    /// # Errors
    /// Rejects invalid control values and nonpositive FM excursions.
    pub fn validate(&self) -> Result<(), String> {
        if !(9e3..=1.5e9).contains(&self.frequency_hz)
            || !(9e3..=1.5e9).contains(&self.stop_hz)
            || !(-110.0..=20.0).contains(&self.level_dbm)
            || !(1e-6..=500.0).contains(&self.sweep_seconds)
        {
            return Err("Invalid RF carrier, level or sweep time".into());
        }
        let minimum = if self.sweep {
            self.frequency_hz.min(self.stop_hz)
        } else {
            self.frequency_hz
        };
        if !(1.0..=1e6).contains(&self.modulation_hz)
            || !(0.0..=100.0).contains(&self.depth_percent)
            || !(0.0..=1e8).contains(&self.deviation_hz)
            || !(0.0..=360.0).contains(&self.phase_degrees)
            || (self.modulation_enabled
                && self.modulation == Modulation::Fm
                && self.deviation_hz >= minimum)
        {
            return Err("Invalid RF modulation".into());
        }
        Ok(())
    }

    /// RMS carrier voltage across a matched termination.
    #[must_use]
    pub fn matched_rms_volts(&self) -> f64 {
        (OUTPUT_OHMS * 10.0_f64.powf((self.level_dbm - 30.0) / 10.0)).sqrt()
    }

    fn frequency(self, t: f64) -> f64 {
        if self.sweep {
            (self.stop_hz - self.frequency_hz)
                .mul_add((t / self.sweep_seconds).min(1.0), self.frequency_hz)
        } else {
            self.frequency_hz
        }
    }

    fn carrier_phase(self, ps: f64) -> f64 {
        let start = self.frequency_hz;
        if !self.sweep {
            return phase(start, ps);
        }
        let stop = self.stop_hz;
        let duration = self.sweep_seconds * 1e12;
        if ps >= duration {
            // Hold the final frequency with the ramp's integrated phase.
            return phase(stop, ps) + phase(start, duration / 2.0) - phase(stop, duration / 2.0);
        }
        // The linear sweep adds (stop - start) × t² / (2 × duration).
        // Carry the rounding residual of t² / duration into the phase.
        let square = ps * ps;
        let scaled = square / duration;
        let residual = ((-scaled).mul_add(duration, square) + ps.mul_add(ps, -square)) / duration;
        let correction = (stop - start) * residual / 2e12;
        phase(start, ps) + phase(stop, scaled / 2.0) - phase(start, scaled / 2.0) + correction
    }

    fn sample(self, ps: f64) -> f64 {
        let mut angle = TAU * self.carrier_phase(ps);
        let mut peak = self.matched_rms_volts() * SQRT_2 * 2.0;
        if self.modulation_enabled {
            let modulation = phase(self.modulation_hz, ps);
            let tone = (TAU * modulation).sin();
            match self.modulation {
                Modulation::Am => peak *= tone.mul_add(self.depth_percent / 100.0, 1.0),
                Modulation::Fm => {
                    angle = tone.mul_add(self.deviation_hz / self.modulation_hz, angle);
                }
                Modulation::Pm => angle = tone.mul_add(self.phase_degrees.to_radians(), angle),
                Modulation::Pulse if modulation.rem_euclid(1.0) >= 0.5 => return 0.0,
                Modulation::Pulse => {}
            }
        }
        peak * angle.sin()
    }
}

#[derive(Debug, Clone)]
pub struct Generator {
    connection: Connection,
    settings: Settings,
    enabled: bool,
    origin: u64,
    changed: u64,
}

impl Generator {
    /// # Errors
    /// Uses channel 1 for the output and reserves channel 2 for its shunt.
    pub fn new(connection: Connection) -> Result<Self, String> {
        if connection.channel().channel != 1 || !matches!(connection.port(), Port::Terminals(_)) {
            return Err("RF generator needs a terminal pair on channel 1".into());
        }
        Ok(Self {
            connection,
            settings: Settings::default(),
            enabled: false,
            origin: 0,
            changed: 0,
        })
    }

    /// # Errors
    /// Refuses foreign instruments and invalid RF ports. Rewiring disarms RF.
    pub fn reconnect(&mut self, connection: Connection) -> Result<(), String> {
        if connection.channel() != self.connection.channel() {
            return Err("Foreign RF port".into());
        }
        if connection != self.connection {
            self.connection = Self::new(connection)?.connection;
            self.enabled = false;
        }
        Ok(())
    }

    #[must_use]
    pub const fn connection(&self) -> &Connection {
        &self.connection
    }
    #[must_use]
    pub const fn settings(&self) -> Settings {
        self.settings
    }
    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    pub const fn reset(&mut self) {
        self.enabled = false;
        self.origin = 0;
        self.changed = 0;
    }

    fn elapsed_ps(&self, at_ps: u64) -> Result<f64, String> {
        if at_ps > LAST_TICK || at_ps < self.changed {
            return Err("Invalid RF timestamp".into());
        }
        // Clock ticks through LAST_TICK have exact binary64 representations.
        #[allow(clippy::cast_precision_loss)]
        Ok((at_ps - self.origin) as f64)
    }

    /// # Errors
    /// Invalid controls and stale ticks leave the running generator untouched.
    pub fn configure(&mut self, settings: Settings, at_ps: u64) -> Result<(), String> {
        self.elapsed_ps(at_ps)?;
        settings.validate()?;
        if self.settings.frequency_hz.to_bits() != settings.frequency_hz.to_bits()
            || self.settings.sweep != settings.sweep
            || self.settings.stop_hz.to_bits() != settings.stop_hz.to_bits()
            || self.settings.sweep_seconds.to_bits() != settings.sweep_seconds.to_bits()
        {
            self.origin = at_ps;
        }
        self.settings = settings;
        self.changed = at_ps;
        Ok(())
    }

    /// # Errors
    /// Requires a valid tick and two distinct connected terminals to turn RF on.
    pub fn set_enabled(&mut self, enabled: bool, at_ps: u64) -> Result<(), String> {
        self.elapsed_ps(at_ps)?;
        if enabled && !matches!(self.connection.port(),Port::Terminals([Some(a),Some(b)]) if a!=b) {
            return Err("Connect both RF terminals before enabling".into());
        }
        if self.enabled != enabled {
            self.enabled = enabled;
            self.origin = at_ps;
        }
        self.changed = at_ps;
        Ok(())
    }

    /// Restart carrier phase and the sweep on the same tick.
    ///
    /// # Errors
    /// Rejects invalid or stale ticks.
    pub fn sync(&mut self, at_ps: u64) -> Result<(), String> {
        self.elapsed_ps(at_ps)?;
        self.origin = at_ps;
        self.changed = at_ps;
        Ok(())
    }

    /// Carrier frequency before modulation.
    ///
    /// # Errors
    /// Rejects invalid or stale ticks.
    pub fn frequency_hz(&self, at_ps: u64) -> Result<f64, String> {
        Ok(self.settings.frequency(self.elapsed_ps(at_ps)? / 1e12))
    }

    /// # Errors
    /// Refuses frequencies above the simulator clock's sampling bandwidth.
    pub fn max_step_ps(&self) -> Result<Option<u64>, String> {
        if !self.enabled {
            return Ok(None);
        }
        let s = self.settings;
        let mut hz = if s.sweep {
            s.frequency_hz.max(s.stop_hz)
        } else {
            s.frequency_hz
        };
        if s.modulation_enabled {
            hz += s.modulation_hz
                + match s.modulation {
                    Modulation::Fm => s.deviation_hz,
                    Modulation::Pm => s.phase_degrees.to_radians() * s.modulation_hz,
                    _ => 0.0,
                };
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ticks = (1e12 / (64.0 * hz)).floor() as u64;
        if ticks == 0 {
            return Err("RF carrier exceeds clock resolution".into());
        }
        Ok(Some(ticks))
    }

    /// # Errors
    /// Rejects stale ticks and invalid instrument bindings.
    pub fn drives(&self, at_ps: u64) -> Result<Vec<DcDrive>, String> {
        let elapsed = self.elapsed_ps(at_ps)?;
        if !self.enabled {
            return Ok(Vec::new());
        }
        let id = self.connection.channel();
        let shunt = id.instrument.circuit.connect(
            ChannelId { channel: 2, ..id },
            self.connection.port().clone(),
        )?;
        Ok(vec![
            DcDrive {
                connection: self.connection.clone(),
                element: DcElement::Amperes(-self.settings.sample(elapsed) / OUTPUT_OHMS),
            },
            DcDrive {
                connection: shunt,
                element: DcElement::Ohms(OUTPUT_OHMS),
            },
        ])
    }
}

#[cfg(test)]
mod tests;
