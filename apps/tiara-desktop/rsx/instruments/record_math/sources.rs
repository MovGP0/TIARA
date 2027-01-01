use super::{Position, RecordingBuffer};
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Radio {
    enabled: bool,
    frequency_hz: Option<f64>,
    level_dbm: Option<f64>,
    #[serde(default)]
    lf_enabled: bool,
    settings: RadioSettings,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RadioSettings {
    level_dbm: f64,
    lf: Option<LowFrequency>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LowFrequency {
    frequency_hz: f64,
    volts: f64,
}

#[derive(Deserialize)]
pub(super) struct Pattern {
    running: bool,
    settings: PatternSettings,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PatternSettings {
    protocol: Option<Protocol>,
    lanes: Vec<Lane>,
    length: f64,
    clock_hz: f64,
    memory: Option<Memory>,
}

#[derive(Deserialize)]
struct Memory {
    count: f64,
}

#[derive(Deserialize)]
struct Lane {
    enabled: bool,
    kind: String,
    bits: String,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum Protocol {
    Lanes,
    Parallel {
        clock: usize,
    },
    Rs232 {
        tx: usize,
    },
    Spi {
        cs: usize,
        clock: usize,
        data: usize,
    },
    I2c {
        clock: usize,
        data: usize,
    },
}

impl Protocol {
    const fn active(&self, channel: usize, enabled: bool) -> bool {
        match *self {
            Self::Lanes => enabled,
            Self::Parallel { clock } => channel == 16 + clock || enabled,
            Self::Rs232 { tx } => channel == tx,
            Self::Spi { cs, clock, data } => channel == cs || channel == clock || channel == data,
            Self::I2c { clock, data } => channel == clock || channel == data,
        }
    }

    const fn units(&self) -> Option<(&'static str, &'static str)> {
        match self {
            Self::Lanes => None,
            Self::Parallel { .. } => Some(("parallel_Hz", "parallel_bytes")),
            Self::Rs232 { .. } => Some(("rs232_Hz", "rs232_bytes")),
            Self::Spi { .. } => Some(("spi_Hz", "spi_bytes")),
            Self::I2c { .. } => Some(("i2c_Hz", "i2c_bytes")),
        }
    }
}

impl RecordingBuffer {
    pub(super) fn radio(&mut self, radio: &Radio) {
        if radio.enabled
            && let Some(hz) = radio.frequency_hz
        {
            self.sample(1, hz, "set_Hz");
            self.sample(
                1,
                radio.level_dbm.unwrap_or(radio.settings.level_dbm),
                "set_dBm",
            );
        }
        if radio.lf_enabled
            && let Some(lf) = &radio.settings.lf
        {
            self.sample(2, lf.frequency_hz, "set_Hz");
            self.sample(
                2,
                lf.volts,
                if lf.frequency_hz == 0.0 {
                    "set_V"
                } else {
                    "set_Vpk"
                },
            );
        }
    }

    pub(super) fn pattern(&mut self, pattern: &Pattern) {
        if !pattern.running {
            return;
        }
        let settings = &pattern.settings;
        let protocol = settings.protocol.as_ref().unwrap_or(&Protocol::Lanes);
        for channel in 0..18 {
            let lane = settings.lanes.get(channel);
            if !protocol.active(channel, lane.is_some_and(|lane| lane.enabled)) {
                continue;
            }
            if let Some((clock, bytes)) = protocol.units() {
                let count = settings.memory.as_ref().map_or(2.0, |memory| memory.count);
                self.add(Position::Pattern, channel, settings.clock_hz, clock);
                self.add(Position::Pattern, channel, count, bytes);
            } else if let Some(lane) = lane {
                if lane.kind == "data" {
                    self.write(Position::Pattern, channel, &lane.bits, &lane.kind);
                } else {
                    self.add(Position::Pattern, channel, settings.length, &lane.kind);
                }
            }
        }
    }
}
