use super::{Command, Modulation, Snapshot, level, modulation};
use crate::instruments::{
    controls::inputs::{Dial, DialCommand, RotaryDial, Scale},
    units::reading,
};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::json;

#[derive(Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Wave {
    #[default]
    Sine,
    Square,
}

impl Wave {
    pub(super) const fn wire(self) -> &'static str {
        match self {
            Self::Sine => "sine",
            Self::Square => "square",
        }
    }

    pub(super) fn parse(text: &str) -> Self {
        if text == "square" {
            Self::Square
        } else {
            Self::Sine
        }
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LowFrequency {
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

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Settings {
    pub frequency_hz: f64,
    pub level_dbm: f64,
    pub modulation: Modulation,
    pub modulation_enabled: bool,
    pub modulation_hz: f64,
    pub depth_percent: f64,
    pub deviation_hz: f64,
    pub phase_degrees: f64,
    pub sweep: bool,
    pub lf: Option<LowFrequency>,
    pub level: Option<Level>,
    pub analog: Option<modulation::Analog>,
    pub pulse: Option<modulation::Pulse>,
    pub train: Option<Switch>,
}

#[derive(Deserialize)]
pub(super) struct Switch {
    pub enabled: bool,
}

#[derive(Deserialize)]
pub(super) struct Level {
    unit: String,
    pub enabled: bool,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Panel {
    pub enabled: bool,
    #[serde(default)]
    pub lf_enabled: bool,
    frequency_hz: Option<f64>,
    level_dbm: Option<f64>,
    pub point: Option<u32>,
    pub pulse: Option<modulation::Status>,
}

#[derive(Deserialize)]
pub(super) struct Channel {
    pub number: u32,
}

impl Settings {
    pub fn display(&self, panel: &Panel) -> (String, String, String) {
        let frequency = if panel.enabled {
            panel.frequency_hz
        } else {
            Some(self.frequency_hz)
        };
        let carrier =
            frequency.map_or_else(|| "Frequency unavailable".into(), |hz| reading(hz, "Hz"));
        let dbm = if panel.enabled && self.sweep {
            panel.level_dbm.unwrap_or(self.level_dbm)
        } else {
            self.level_dbm
        };
        let unit = self
            .level
            .as_ref()
            .map_or("dbm", |level| level.unit.as_str());
        let power = 1e-3 * js_sys::Math::pow(10., dbm / 10.);
        (
            carrier,
            level::rf_nominal_text(unit, dbm),
            reading((50. * power).sqrt(), "V"),
        )
    }
}

pub(super) const fn logarithmic(value: f64, min: f64, max: f64) -> Scale {
    Scale {
        value,
        min,
        max,
        logarithmic: true,
        coarse: 2.,
        fine: 1.01,
    }
}

pub(super) const fn linear(value: f64, min: f64, max: f64, coarse: f64, fine: f64) -> Scale {
    Scale {
        value,
        min,
        max,
        logarithmic: false,
        coarse,
        fine,
    }
}

impl Snapshot {
    pub fn dial(
        &self,
        label: &'static str,
        unit: &str,
        scale: Scale,
        locked: bool,
        send: Callback<Command>,
        update: impl Fn(f64) -> serde_json::Value + 'static,
    ) -> Element {
        let value = scale.value;
        let view = Dial {
            id: format!("{}-{}", self.id, label.replace(' ', "-")),
            label: label.into(),
            unit: unit.into(),
            linked: false,
            disabled: self.panel.is_none() || locked,
            scale,
        };
        rsx! {
            RotaryDial {
                view,
                send:move |event:DialCommand|{
                    if Some(event.value) != Some(value) {
                        send.call(Command::Change(update(event.value)));
                    }
                }
            }
        }
    }

    pub fn low_frequency(&self, send: Callback<Command>) -> Element {
        let lf = self.settings.lf.unwrap_or_default();
        let limit = if lf.waveform == Wave::Sine {
            200_000.
        } else {
            20_000.
        };
        let dc = lf.frequency_hz == 0.;
        let frequency = linear(lf.frequency_hz, 0., limit, 100., 1.);
        let level = linear(lf.volts, if dc { -3. } else { 0. }, 3., 0.1, 0.01);
        rsx! {
            {self.dial("LF frequency","Hz",frequency,false,send,move |frequency_hz|json!({"lf":LowFrequency{frequency_hz,..lf}}))}
            {self.dial(if dc {"LF DC"} else {"LF peak"},"V",level,false,send,move |volts|json!({"lf":LowFrequency{volts,..lf}}))}
        }
    }
}
