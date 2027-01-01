use super::controls::{key, slot, status};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

use super::units;

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum Mode {
    Resistance,
    Impedance { frequency_hz: f64 },
}
impl Mode {
    const DEFAULT: Self = Self::Impedance {
        frequency_hz: 1000.0,
    };
    const fn hz(self) -> Option<f64> {
        match self {
            Self::Resistance => None,
            Self::Impedance { frequency_hz } => Some(frequency_hz),
        }
    }
    fn label(self) -> String {
        self.hz()
            .map_or_else(|| "DC".into(), |hz| units::editable(hz, "Hz"))
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(clippy::struct_excessive_bools, reason = "Independent panel controls")]
struct ControlPanel {
    settings: Mode,
    original: Mode,
    supports_dc: bool,
    held: bool,
    stopped: bool,
    saving: bool,
}

#[derive(Clone, Serialize)]
enum SettingsCommand {
    Change(Mode),
    Toggle,
    Reset(Mode),
}

#[derive(Clone)]
enum EditCommand {
    Dc,
    Toggle,
    Reset,
    Restore,
    Frequency,
    Draft(String),
    Commit,
    Revert,
}

crate::instrument_view!(ImpedanceMeter, ControlPanel, SettingsCommand, controls);

fn controls(view: &ControlPanel, emit: Callback<SettingsCommand>) -> Element {
    use EditCommand::{Commit, Dc, Draft, Frequency, Reset, Restore, Revert, Toggle};
    let held = view.held;
    let mode = view.settings;
    let original = view.original;
    let hz = mode.hz();
    let mut draft = use_signal(|| None::<String>);
    let mut invalid = use_signal(|| false);
    let send = use_callback(move |action| {
        invalid.set(false);
        let change = match action {
            Draft(text) => {
                draft.set(Some(text));
                return;
            }
            Commit => {
                let Some(text) = draft() else { return };
                let Some(frequency_hz) = units::parse(&text, "Hz").filter(|n| *n > 0.0) else {
                    invalid.set(true);
                    return;
                };
                (Some(frequency_hz) != hz)
                    .then_some(SettingsCommand::Change(Mode::Impedance { frequency_hz }))
            }
            Revert => None,
            Toggle => Some(SettingsCommand::Toggle),
            Reset => Some(SettingsCommand::Reset(Mode::DEFAULT)),
            Restore => Some(SettingsCommand::Change(original)),
            Dc => Some(SettingsCommand::Change(match (mode, original) {
                (Mode::Resistance, Mode::Resistance) => Mode::DEFAULT,
                (Mode::Resistance, _) => original,
                _ => Mode::Resistance,
            })),
            Frequency => {
                let frequency_hz = [100.0, 120.0, 1000.0, 10_000.0, 100_000.0]
                    .into_iter()
                    .find(|n| *n > hz.unwrap_or_default())
                    .unwrap_or(100.0);
                Some(SettingsCommand::Change(Mode::Impedance { frequency_hz }))
            }
        };
        draft.set(None);
        if let Some(command) = change {
            emit.call(command);
        }
    });
    let frequency = hz.map(|_| draft().unwrap_or_else(|| mode.label()));
    let original = original.label();
    let unchanged = mode.label() == original;
    rsx! {
        {slot("reading")}
        if let Some(value) = frequency {
            div { class: "quick-frequency",
                label { "Test frequency"
                    input { value: "{value}", aria_invalid: invalid().to_string(), disabled: held,
                        oninput: move |event| send.call(Draft(event.value())),
                        onblur: move |_| send.call(Commit),
                        onfocus: move |event| {
                            if let Some(field) = event.as_web_event().target().and_then(|v| v.dyn_into::<web_sys::HtmlInputElement>().ok()) {
                                field.select();
                            }
                        },
                        onkeydown: move |event| {
                            let action = match event.key() {
                                Key::Enter => Commit,
                                Key::Escape => Revert,
                                _ => return,
                            };
                            event.prevent_default();
                            event.stop_propagation();
                            send.call(action);
                        }
                    }
                }
                {key("Freq", None, held, send, Frequency)}
            }
            if invalid() { small { role: "alert", "Enter a positive frequency, such as 120 Hz or 1 kHz." } }
        }
        div { class: "quick-keys",
            if view.supports_dc { {key("DC Ω", Some(hz.is_none()), held, send, Dc)} }
            {key(if view.stopped { "Run" } else { "Stop" }, None, false, send, Toggle)}
            {key("Reset", None, held, send, Reset)}
        }
        button { class: "quick-origin", disabled: held || unchanged,
            onclick: move |_| send.call(Restore), "Use schematic ({original})" }
        if view.saving { small { "Saving settings…" } }
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum Sample {
    Open,
    Short,
    Finite { impedance: Impedance },
}
#[derive(Deserialize)]
struct Impedance {
    real: Option<f64>,
    magnitude: Option<f64>,
    phase: Option<f64>,
}
#[derive(Deserialize)]
struct Screen {
    state: String,
    reading: Option<Sample>,
    dc: bool,
    waiting: bool,
    error: Option<String>,
}

#[derive(Clone, Serialize)]
enum ReadingCommand {
    Hold,
    Next,
}

crate::instrument_view!(ImpedanceReading, Screen, ReadingCommand, screen);

fn screen(view: &Screen, send: Callback<ReadingCommand>) -> Element {
    let held = view.state == "held";
    let (primary, phase) = match &view.reading {
        Some(Sample::Open) => ("Open".into(), None),
        Some(Sample::Short) => ("Short".into(), None),
        Some(Sample::Finite { impedance }) => {
            let value = if view.dc {
                impedance.real
            } else {
                impedance.magnitude
            };
            (
                value.map_or_else(|| "—".into(), |v| units::reading(v, "Ω")),
                impedance.phase,
            )
        }
        None => ("—".into(), None),
    };
    let phase = phase.map_or_else(
        || "—".into(),
        |n| {
            let rounded = (n * 1000.0).round() / 1000.0;
            if rounded == 0.0 {
                "0°".into()
            } else {
                format!("{rounded}°")
            }
        },
    );
    rsx! {
        div { class: "vi-screen",
            {status(&view.state)}
            if held || view.state == "live" {
                div { class: "quick-keys",
                    if held { {key("Next", None, view.waiting, send, ReadingCommand::Next)} }
                    {key(if held { "Release" } else { "Hold" }, None, false, send, ReadingCommand::Hold)}
                }
            }
            output { "{primary}" }
            span { if view.dc { "DC resistance" } else { "Phase {phase}" } }
            if view.waiting { small { role: "status", class: "quick-pending", "Waiting for a stable reading…" } }
            if let Some(error) = &view.error {
                if !error.is_empty() { small { role: "alert", class: "quick-pending", "{error}" } }
            }
        }
    }
}
