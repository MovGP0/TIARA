use super::{Position, RecordingBuffer, Tick};
use serde::Deserialize;

#[derive(Deserialize)]
pub(super) struct Meter {
    held: bool,
    schedule: Option<Schedule>,
    reading: Reading,
    secondary: Option<Reading>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Schedule {
    last_reading_ps: Option<Tick>,
    #[serde(default)]
    secondary: bool,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Reading {
    Value {
        value: f64,
        unit: String,
    },
    #[serde(other)]
    Unavailable,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(super) enum Measurement {
    #[serde(alias = "ammeter", rename = "voltmeter")]
    Quick {
        held: bool,
        reading: QuickReading,
    },
    Finite {
        impedance: Impedance,
    },
    Lcr {
        panel: Panel,
    },
    #[serde(other)]
    Other,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(super) enum QuickReading {
    Frequency {
        hertz: f64,
    },
    Value {
        volts: Option<f64>,
        amperes: Option<f64>,
    },
    #[serde(other)]
    Unavailable,
}

#[derive(Deserialize)]
pub(super) struct Panel {
    display: Option<Display>,
}

#[derive(Deserialize)]
struct Display {
    impedance: Option<Impedance>,
}

#[derive(Deserialize)]
pub(super) struct Impedance {
    real: f64,
    imaginary: f64,
}

#[derive(Deserialize)]
pub(super) struct Power {
    state: State,
    volts: f64,
    amperes: f64,
    watts: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum State {
    Off,
    Open,
    Waiting,
    #[serde(other)]
    Active,
}

impl RecordingBuffer {
    pub(super) fn meter(&mut self, meter: &Meter) {
        // A shared scope may publish the same completed conversion many times.
        let (position, channel, reading) = if let Some(schedule) = &meter.schedule {
            let Some(tick) = &schedule.last_reading_ps else {
                self.cursors.dc = None;
                return;
            };
            if self.cursors.dc.as_ref() == Some(tick) {
                return;
            }
            self.cursors.dc = Some(tick.clone());
            if schedule.secondary {
                (Position::Clock(tick), 2, meter.secondary.as_ref())
            } else {
                (Position::Clock(tick), 1, Some(&meter.reading))
            }
        } else {
            (Position::Sample, 1, Some(&meter.reading))
        };
        if !meter.held
            && let Some(Reading::Value { value, unit }) = reading
        {
            self.add(position, channel, *value, unit);
        }
    }

    pub(super) fn measurement(&mut self, measurement: &Measurement) {
        let impedance = match measurement {
            Measurement::Quick {
                held: false,
                reading,
            } => {
                match reading {
                    QuickReading::Frequency { hertz } => self.sample(1, *hertz, "Hz"),
                    QuickReading::Value {
                        volts: Some(volts), ..
                    } => self.sample(1, *volts, "V"),
                    QuickReading::Value {
                        amperes: Some(amperes),
                        ..
                    } => self.sample(1, *amperes, "A"),
                    _ => {}
                }
                return;
            }
            Measurement::Finite { impedance } => Some(impedance),
            Measurement::Lcr { panel } => panel.display.as_ref().and_then(|d| d.impedance.as_ref()),
            _ => None,
        };
        if let Some(z) = impedance {
            self.sample(1, z.real, "ohm_real");
            self.sample(1, z.imaginary, "ohm_imag");
        }
    }

    pub(super) fn power(&mut self, readings: &[Power], tick: Option<&Tick>, legacy: bool) {
        if !legacy && self.cursors.dc.as_ref() == tick {
            return;
        }
        self.cursors.dc = tick.cloned();
        if !legacy && tick.is_none() {
            return;
        }
        let at = tick.map_or(Position::Sample, Position::Clock);
        for (index, reading) in readings.iter().enumerate() {
            if matches!(reading.state, State::Active) {
                self.add(at, index + 1, reading.volts, "V");
                self.add(at, index + 1, reading.amperes, "A");
                self.add(at, index + 1, reading.watts, "W");
            }
        }
    }
}
