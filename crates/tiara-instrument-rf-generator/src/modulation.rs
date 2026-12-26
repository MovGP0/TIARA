//! Analytic sources and simulated auxiliary connectors. AUX signals belong
//! to one generator and use the same picosecond clock as its RF output.
use super::{Deserialize, Serialize, TAU, phase, ticks, train};
use tiara_simulation::instrument::picoseconds;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Wave {
    #[default]
    Sine,
    Square,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Coupling {
    #[default]
    Ac,
    Dc,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct External {
    pub waveform: Wave,
    pub frequency_hz: f64,
    pub volts_pp: f64,
    pub offset_volts: f64,
    pub coupling: Coupling,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Analog {
    pub waveform: Wave,
    pub external: Option<External>,
}

impl Analog {
    pub(super) fn validate(self, rate: f64) -> Result<(), String> {
        let limit = if self.waveform == Wave::Square {
            20e3
        } else {
            100e3
        };
        if !(10.0..=limit).contains(&rate) {
            return Err(format!(
                "Internal modulation rate must be 10 Hz to {} kHz.",
                limit / 1e3
            ));
        }
        if let Some(ext) = self.external
            && (!(1.0..=1e6).contains(&ext.frequency_hz)
                || !(0.0..=1.0).contains(&ext.volts_pp)
                || !ext.offset_volts.is_finite()
                || ext.offset_volts.abs().mul_add(2., ext.volts_pp) > 1.)
        {
            return Err(
                "Simulated EXT MOD requires 1 Hz–1 MHz and a signal within ±0.5 V including bias."
                    .into(),
            );
        }
        Ok(())
    }

    pub(super) fn rate(self, rate: f64) -> f64 {
        self.external.map_or(rate, |e| e.frequency_hz)
    }

    // One volt peak-to-peak corresponds to full scale. Ideal AC coupling
    // removes the DC component of the simulated periodic input.
    pub(super) fn signal(self, rate: f64, ps: f64) -> (f64, f64, f64) {
        let (wave, frequency, scale, bias) =
            self.external.map_or((self.waveform, rate, 1., 0.), |ext| {
                (
                    ext.waveform,
                    ext.frequency_hz,
                    ext.volts_pp,
                    if ext.coupling == Coupling::Dc {
                        2. * ext.offset_volts
                    } else {
                        0.
                    },
                )
            });
        let cycles = phase(frequency, ps).rem_euclid(1.);
        let (value, integral) = match wave {
            Wave::Sine => {
                let (sine, cosine) = (TAU * cycles).sin_cos();
                (sine, (1. - cosine) / TAU)
            }
            Wave::Square => {
                if cycles < 0.5 {
                    (1., cycles)
                } else {
                    (-1., 1. - cycles)
                }
            }
        };
        (
            scale.mul_add(value, bias),
            scale * integral / frequency,
            bias,
        )
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Trigger {
    #[default]
    Auto,
    External,
    Gate,
    Key,
    Bus,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Pulse {
    pub external: bool,
    pub period_seconds: f64,
    pub width_seconds: f64,
    pub trigger: Trigger,
    pub delay_seconds: f64,
    pub inverse: bool,
    pub output: bool,
}

impl Default for Pulse {
    fn default() -> Self {
        Self {
            external: false,
            period_seconds: 100e-6,
            width_seconds: 50e-6,
            trigger: Trigger::Auto,
            delay_seconds: 10e-9,
            inverse: false,
            output: false,
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Timing {
    period: u64,
    width: u64,
    delay: u64,
    train: Option<train::Compiled>,
}

impl Pulse {
    pub(super) fn timing(self, train: &train::Settings) -> Result<Timing, String> {
        if !(40e-9..=170.).contains(&self.period_seconds)
            || !(10e-9..=170.).contains(&self.width_seconds)
            || !(10e-9..=170.).contains(&self.delay_seconds)
        {
            return Err(
                "Pulse period must be 40 ns–170 s. Width and trigger delay must be 10 ns–170 s."
                    .into(),
            );
        }
        let timing = Timing {
            period: picoseconds(self.period_seconds)?,
            width: picoseconds(self.width_seconds)?,
            delay: picoseconds(self.delay_seconds)?,
            train: train.compile()?,
        };
        if timing.width + 10_000 > timing.period {
            return Err("Pulse width must leave at least 10 ns off time.".into());
        }
        Ok(timing)
    }
}

impl Timing {
    pub(super) fn step(&self) -> f64 {
        let minimum = self.train.as_ref().map_or_else(
            || self.width.min(self.period - self.width),
            |train| train.shortest,
        );
        ticks(minimum) / 4.
    }

    fn high(&self, elapsed: u64, continuous: bool) -> bool {
        if let Some(train) = &self.train {
            return train.high(elapsed, continuous);
        }
        let phase = if continuous {
            elapsed % self.period
        } else {
            elapsed
        };
        phase < self.width
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct Inputs {
    pub pulse: bool,
    pub trigger: bool,
    pub event: Option<u64>,
}

impl Inputs {
    pub(super) fn high(self, pulse: Pulse, timing: &Timing, at: u64, origin: u64) -> bool {
        if pulse.external {
            return self.pulse;
        }
        match pulse.trigger {
            Trigger::Auto | Trigger::Gate => {
                (pulse.trigger != Trigger::Gate || self.trigger != pulse.inverse)
                    && timing.high(at - origin, true)
            }
            Trigger::Key | Trigger::Bus | Trigger::External => {
                let delay = if pulse.trigger == Trigger::External {
                    timing.delay
                } else {
                    0
                };
                self.event
                    .and_then(|event| at.checked_sub(event + delay))
                    .is_some_and(|elapsed| timing.high(elapsed, false))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Event {
    PulseIn(bool),
    TriggerIn(bool),
    Key,
    Bus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PulseStatus {
    pub pulse_in: bool,
    pub trigger_in: bool,
    pub gate: bool,
    pub output: Option<bool>,
}

impl super::Generator {
    /// Drive one instrument's auxiliary connector or issue a trigger.
    /// # Errors
    /// Rejects stale events and events for an inactive trigger mode.
    pub fn event(&mut self, event: Event, at: u64) -> Result<(), String> {
        self.elapsed_ps(at)?;
        let pulse = self.settings.pulse;
        if self.settings.modulation != super::Modulation::Pulse || !self.settings.modulation_enabled
        {
            return Err("Turn on pulse modulation before sending a trigger.".into());
        }
        match (event, pulse.external, pulse.trigger) {
            (Event::PulseIn(value), true, _) => self.inputs.pulse = value,
            (Event::TriggerIn(value), false, Trigger::External | Trigger::Gate) => {
                if pulse.trigger == Trigger::External
                    && self.inputs.trigger != value
                    && value != pulse.inverse
                {
                    self.inputs.event = Some(at);
                }
                self.inputs.trigger = value;
            }
            (Event::Key, false, Trigger::Key) | (Event::Bus, false, Trigger::Bus) => {
                self.inputs.event = Some(at);
            }
            _ => return Err("Select the matching pulse source and trigger mode.".into()),
        }
        self.changed = at;
        Ok(())
    }

    /// Read logical connector levels independently of the RF output switch.
    /// # Errors
    /// Rejects stale simulation ticks.
    pub fn pulse_status(&self, at: u64) -> Result<PulseStatus, String> {
        self.elapsed_ps(at)?;
        let pulse = self.settings.pulse;
        let gate = self.settings.modulation == super::Modulation::Pulse
            && self.settings.modulation_enabled
            && self.inputs.high(pulse, &self.timing, at, self.pulse_start);
        Ok(PulseStatus {
            pulse_in: self.inputs.pulse,
            trigger_in: self.inputs.trigger,
            gate,
            output: (!pulse.external && pulse.output).then_some(gate),
        })
    }
}
