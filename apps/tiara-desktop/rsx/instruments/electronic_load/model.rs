use super::{diagnostics::Test, program::StepList, setup::Mode};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Settings {
    pub mode: Mode,
    pub amperes: f64,
    pub volts: f64,
    pub ohms: f64,
    pub watts: f64,
    pub ovp_volts: Option<f64>,
    pub ocp_amperes: Option<f64>,
    pub opp_watts: Option<f64>,
    pub dynamic: bool,
    pub high_amperes: f64,
    pub low_seconds: f64,
    pub high_seconds: f64,
    pub slew_amperes_per_second: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range: Option<String>,
    pub static_slew: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub von_volts: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub von_latch: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remote_sense: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub program: Option<Program>,
    pub test: Option<Test>,
}

#[derive(Deserialize, Serialize, Clone, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(super) struct Program {
    pub kind: String,
    pub trigger: String,
    pub fall_amperes_per_second: Option<f64>,
    pub list: Option<StepList>,
}

impl Default for Program {
    fn default() -> Self {
        Self {
            kind: "continuous".into(),
            trigger: "manual".into(),
            fall_amperes_per_second: None,
            list: None,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Range {
    pub unit: &'static str,
    pub min: f64,
    pub max: f64,
    pub labels: &'static [&'static str],
}

impl Settings {
    pub fn limits(&self) -> Range {
        let low = self.range.as_deref() == Some("low");
        match self.mode {
            Mode::CC => Range {
                unit: "A",
                min: 0.,
                max: if low { 4. } else { 40. },
                labels: &["0–4 A", "0–40 A"],
            },
            Mode::CV => Range {
                unit: "V",
                min: 0.,
                max: if low { 15. } else { 150. },
                labels: &["0–15 V", "0–150 V"],
            },
            Mode::CR => Range {
                unit: "Ω",
                min: if self.range.as_deref() == Some("high") {
                    2.
                } else {
                    0.08
                },
                max: if low { 15. } else { 15000. },
                labels: &["0.08–15 Ω", "2 Ω–15 kΩ"],
            },
            Mode::CP => Range {
                unit: "W",
                min: 0.,
                max: 200.,
                labels: &[],
            },
        }
    }

    pub const fn setpoint(&self) -> f64 {
        match self.mode {
            Mode::CC => self.amperes,
            Mode::CV => self.volts,
            Mode::CR => self.ohms,
            Mode::CP => self.watts,
        }
    }

    pub fn list(&self) -> Option<&StepList> {
        self.program.as_ref()?.list.as_ref()
    }

    pub fn automated(&self) -> bool {
        self.dynamic || self.test.is_some() || self.list().is_some()
    }

    pub fn restore(&self) -> bool {
        let range = self.limits();
        (self.test.is_some() || self.list().is_some())
            && !(range.min..=range.max).contains(&self.setpoint())
    }

    pub fn program_mut(&mut self) -> &mut Program {
        self.program.get_or_insert_with(Program::default)
    }

    pub fn toggle_list(&mut self) {
        if self.restore() {
            self.range = Some("auto".into());
        }
        let list = self.list().is_none().then(|| StepList::new(self));
        self.program_mut().list = list;
    }

    pub fn select_test(&mut self, kind: &str) {
        if kind.is_empty() {
            if self.restore() {
                self.range = Some("auto".into());
            }
            self.test = None;
        } else {
            self.mode = if kind == "opp" { Mode::CP } else { Mode::CC };
            self.test = Some(Test::new(kind));
        }
    }
}

pub(super) type Update = Box<dyn FnOnce(&mut Settings)>;

#[derive(Clone, Copy)]
pub(super) struct Controller(pub Callback<Update>);

impl Controller {
    pub fn edit(self, update: impl FnOnce(&mut Settings) + 'static) {
        self.0.call(Box::new(update));
    }
}
