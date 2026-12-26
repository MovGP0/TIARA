//! Synthesized RF source based on the [DSG815](https://www.rigol.com/dam/global/downloads/brochures/en/user-manual/rf-signal-generators/DSG800_UserGuide_EN.pdf#page=95).
//!
//! The dBm setting specifies unmodulated power into 50 ohms. The model
//! represents that source with a Norton pair. RF and LF run on one clock. Modulation and RF output are independent switches.

use serde::{Deserialize, Serialize};
use std::f64::consts::{SQRT_2, TAU};
use std::sync::Arc;
use tiara_simulation::instrument::{ChannelId, Connection, DcDrive, DcElement, LAST_TICK, Port};
pub mod level;
mod lf;
pub use lf::LowFrequency;
mod modulation;
pub mod scan;
mod sweep;
pub mod train;
pub use modulation::{Analog, Coupling, Event, External, Pulse, PulseStatus, Trigger, Wave};
use modulation::{Inputs, Timing};
use sweep::Segment;
pub use sweep::{Manner, Point, Sequence, Sweep};

pub const OUTPUT_OHMS: f64 = 50.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Modulation {
    Am,
    Fm,
    Pm,
    Pulse,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// Omitted for the original continuous one-shot chirp.
    #[serde(default)]
    pub program: Option<Box<Sweep>>,
    #[serde(default)]
    pub analog: Analog,
    #[serde(default)]
    pub pulse: Pulse,
    #[serde(default)]
    pub lf: LowFrequency,
    #[serde(default)]
    pub level: level::Settings,
    #[serde(default)]
    pub train: train::Settings,
    #[serde(default)]
    pub scan: scan::Settings,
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
            program: None,
            analog: Analog::default(),
            pulse: Pulse::default(),
            lf: LowFrequency::default(),
            level: level::Settings::default(),
            train: train::Settings::default(),
            scan: scan::Settings::default(),
        }
    }
}

#[allow(
    clippy::cast_precision_loss,
    reason = "The clock restricts ticks to exact binary64 integers."
)]
const fn ticks(ps: u64) -> f64 {
    ps as f64
}

fn matched(level: f64) -> f64 {
    (OUTPUT_OHMS * 10.0_f64.powf((level - 30.0) / 10.0)).sqrt()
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
        self.compile().map(|_| ())
    }

    fn compile(&self) -> Result<(Timing, Arc<[Segment]>), String> {
        if !(9e3..=1.5e9).contains(&self.frequency_hz)
            || !(9e3..=1.5e9).contains(&self.stop_hz)
            || !(-110.0..=20.0).contains(&self.level_dbm)
            || !(1e-6..=500.0).contains(&self.sweep_seconds)
        {
            return Err("Invalid RF carrier, level or sweep time".into());
        }
        self.analog.validate(self.modulation_hz)?;
        self.lf.validate()?;
        self.level.validate()?;
        self.scan.validate(self.program.is_some())?;
        let timing = self.pulse.timing(&self.train)?;
        let steps = self
            .program
            .as_ref()
            .map(|p| p.compile(self))
            .transpose()?
            .unwrap_or_default();
        self.level.validate_output(self, &steps)?;
        let (minimum, maximum) = if self.sweep && !steps.is_empty() {
            steps.iter().fold((f64::INFINITY, 0_f64), |(min, max), s| {
                (min.min(s.point.frequency_hz), max.max(s.point.frequency_hz))
            })
        } else if self.sweep {
            (
                self.frequency_hz.min(self.stop_hz),
                self.frequency_hz.max(self.stop_hz),
            )
        } else {
            (self.frequency_hz, self.frequency_hz)
        };
        if !(0.0..=100.0).contains(&self.depth_percent)
            || !(0.0..=1e8).contains(&self.deviation_hz)
            || !(0.0..=360.0).contains(&self.phase_degrees)
            || (self.modulation_enabled
                && self.modulation == Modulation::Fm
                && (self.deviation_hz >= minimum || maximum + self.deviation_hz > 1.5e9))
        {
            return Err("Invalid RF modulation".into());
        }
        Ok((timing, if self.sweep { steps } else { Arc::default() }))
    }

    /// RMS carrier voltage across a matched termination.
    #[must_use]
    pub fn matched_rms_volts(&self) -> f64 {
        matched(self.level_dbm)
    }

    fn frequency(&self, t: f64) -> f64 {
        if self.sweep {
            (self.stop_hz - self.frequency_hz)
                .mul_add((t / self.sweep_seconds).min(1.0), self.frequency_hz)
        } else {
            self.frequency_hz
        }
    }

    fn carrier_phase(&self, ps: f64) -> f64 {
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

    fn voltage(&self, ps: f64, turns: f64, level: f64, gate: bool) -> f64 {
        let mut angle = TAU * turns;
        let mut peak = matched(level) * SQRT_2 * 2.0;
        if self.modulation_enabled {
            let (tone, integral, bias) = self.analog.signal(self.modulation_hz, ps);
            match self.modulation {
                Modulation::Am => peak *= tone.mul_add(self.depth_percent / 100.0, 1.0),
                Modulation::Fm => {
                    let extra = self
                        .deviation_hz
                        .mul_add(integral, phase(self.deviation_hz * bias, ps));
                    angle = TAU.mul_add(extra.fract(), angle);
                }
                Modulation::Pm => angle = tone.mul_add(self.phase_degrees.to_radians(), angle),
                Modulation::Pulse if !gate => return 0.0,
                Modulation::Pulse => {}
            }
        }
        peak * angle.sin()
    }
}

#[derive(Debug, Clone)]
pub struct Generator {
    connection: Connection,
    lf_connection: Option<Connection>,
    lf_enabled: bool,
    lf_origin: u64,
    scan: scan::State,
    settings: Settings,
    enabled: bool,
    origin: u64,
    changed: u64,
    steps: Arc<[Segment]>,
    timing: Timing,
    inputs: Inputs,
    pulse_start: u64,
}

impl Generator {
    /// # Errors
    /// Uses channels 1 and 2 for RF and LF, and 3 and 4 for their shunts.
    pub fn new(connection: Connection) -> Result<Self, String> {
        if connection.channel().channel != 1 || !matches!(connection.port(), Port::Terminals(_)) {
            return Err("RF generator needs a terminal pair on channel 1".into());
        }
        let settings = Settings::default();
        let (timing, steps) = settings.compile()?;
        Ok(Self {
            connection,
            lf_connection: None,
            lf_enabled: false,
            lf_origin: 0,
            scan: scan::State::NEW,
            settings,
            timing,
            steps,
            inputs: Inputs::default(),
            pulse_start: 0,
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
            self.scan = scan::State::NEW;
            self.inputs = Inputs::default();
        }
        Ok(())
    }

    #[must_use]
    pub const fn connection(&self) -> &Connection {
        &self.connection
    }
    #[must_use]
    pub const fn settings(&self) -> &Settings {
        &self.settings
    }
    #[must_use]
    pub const fn enabled(&self) -> bool {
        self.enabled
    }

    pub const fn reset(&mut self) {
        self.enabled = false;
        self.lf_enabled = false;
        self.lf_origin = 0;
        self.scan = scan::State::NEW;
        self.origin = 0;
        self.changed = 0;
        self.pulse_start = 0;
        self.inputs = Inputs {
            pulse: false,
            trigger: false,
            event: None,
        };
    }

    fn elapsed_ps(&self, at_ps: u64) -> Result<u64, String> {
        if at_ps > LAST_TICK || at_ps < self.changed {
            return Err("Invalid RF timestamp".into());
        }
        Ok(at_ps - self.origin)
    }

    /// # Errors
    /// Invalid controls and stale ticks leave the running generator untouched.
    pub fn configure(&mut self, settings: Settings, at_ps: u64) -> Result<(), String> {
        self.elapsed_ps(at_ps)?;
        let (timing, steps) = settings.compile()?;
        if self.settings.frequency_hz.to_bits() != settings.frequency_hz.to_bits()
            || self.settings.sweep != settings.sweep
            || self.settings.stop_hz.to_bits() != settings.stop_hz.to_bits()
            || self.settings.sweep_seconds.to_bits() != settings.sweep_seconds.to_bits()
            || self.settings.program != settings.program
            || (settings.sweep
                && settings.program.is_some()
                && self.settings.level_dbm.to_bits() != settings.level_dbm.to_bits())
        {
            self.origin = at_ps;
            self.scan = scan::State::NEW;
        } else if self.settings.scan != settings.scan && settings.sweep {
            self.scan = scan::State::restart(at_ps, self.carrier(at_ps)?.turns);
        }
        if settings.lf.waveform != self.settings.lf.waveform
            || settings.lf.frequency_hz.to_bits() != self.settings.lf.frequency_hz.to_bits()
        {
            self.lf_origin = at_ps;
        }
        // Monitoring the pulse output must not disturb an armed trigger.
        if timing != self.timing
            || settings.pulse.trigger != self.settings.pulse.trigger
            || settings.pulse.external != self.settings.pulse.external
            || settings.pulse.inverse != self.settings.pulse.inverse
            || settings.modulation != self.settings.modulation
            || settings.modulation_enabled != self.settings.modulation_enabled
        {
            self.inputs = Inputs::default();
            self.pulse_start = at_ps;
        }
        self.timing = timing;
        self.steps = steps;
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
            self.scan = scan::State::NEW;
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
        self.scan = scan::State::NEW;
        self.pulse_start = at_ps;
        self.inputs.event = None;
        self.changed = at_ps;
        Ok(())
    }

    /// Carrier frequency before modulation.
    ///
    /// # Errors
    /// Rejects invalid or stale ticks.
    pub fn frequency_hz(&self, at_ps: u64) -> Result<f64, String> {
        Ok(self.carrier(at_ps)?.frequency_hz)
    }

    /// Programmed dBm before applying modulation.
    /// # Errors
    /// Rejects stale simulation ticks.
    pub fn level_dbm(&self, at_ps: u64) -> Result<f64, String> {
        Ok(self.carrier(at_ps)?.level_dbm)
    }

    /// Original point number, including on the return leg.
    /// # Errors
    /// Rejects stale simulation ticks.
    pub fn point(&self, at_ps: u64) -> Result<Option<usize>, String> {
        Ok(self.carrier(at_ps)?.point)
    }

    /// # Errors
    /// Refuses frequencies above the simulator clock's sampling bandwidth.
    pub fn max_step_ps(&self) -> Result<Option<u64>, String> {
        let s = &self.settings;
        let lf = if self.lf_enabled && s.lf.frequency_hz > 0. {
            Some(tiara_simulation::instrument::picoseconds(
                (64. * s.lf.frequency_hz).recip().min(1.),
            )?)
        } else {
            None
        };
        if !self.enabled {
            return Ok(lf);
        }
        let mut hz = if !self.steps.is_empty() {
            self.steps
                .iter()
                .map(|s| s.point.frequency_hz)
                .fold(0., f64::max)
        } else if s.sweep {
            s.frequency_hz.max(s.stop_hz)
        } else {
            s.frequency_hz
        };
        let mut limit = f64::INFINITY;
        if s.modulation_enabled && s.modulation == Modulation::Pulse {
            if !s.pulse.external {
                limit = self.timing.step();
            }
        } else if s.modulation_enabled {
            let rate = s.analog.rate(s.modulation_hz);
            hz += rate
                + match s.modulation {
                    Modulation::Fm => s.deviation_hz,
                    Modulation::Pm => s.phase_degrees.to_radians() * rate,
                    _ => 0.0,
                };
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let ticks = (1e12 / (64.0 * hz)).min(limit).floor() as u64;
        if ticks == 0 {
            return Err("RF carrier exceeds clock resolution".into());
        }
        Ok(Some(lf.map_or(ticks, |step| step.min(ticks))))
    }

    /// # Errors
    /// Rejects stale ticks and invalid instrument bindings.
    pub fn drives(&self, at_ps: u64) -> Result<Vec<DcDrive>, String> {
        let elapsed = self.elapsed_ps(at_ps)?;
        let mut drives = Vec::with_capacity(4);
        if self.enabled {
            let carrier = self.carrier(at_ps)?;
            let level = self
                .settings
                .level
                .corrected(carrier.frequency_hz, carrier.level_dbm);
            let gate = self
                .inputs
                .high(self.settings.pulse, &self.timing, at_ps, self.pulse_start);
            let voltage = self
                .settings
                .voltage(ticks(elapsed), carrier.turns, level, gate);
            drives.extend(source_pair(&self.connection, voltage)?);
        }
        if self.lf_enabled {
            let lf = self.lf_connection.as_ref().ok_or("Missing LF connection")?;
            drives.extend(source_pair(
                lf,
                2. * self.settings.lf.voltage(at_ps - self.lf_origin),
            )?);
        }
        Ok(drives)
    }
}

fn source_pair(port: &Connection, open_volts: f64) -> Result<[DcDrive; 2], String> {
    let id = port.channel();
    let shunt = id.instrument.circuit.connect(
        ChannelId {
            channel: id.channel + 2,
            ..id
        },
        port.port().clone(),
    )?;
    Ok([
        DcDrive {
            connection: port.clone(),
            element: DcElement::Amperes(-open_volts / OUTPUT_OHMS),
        },
        DcDrive {
            connection: shunt,
            element: DcElement::Ohms(OUTPUT_OHMS),
        },
    ])
}

#[cfg(test)]
mod tests;
