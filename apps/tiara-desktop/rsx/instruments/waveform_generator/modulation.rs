use super::{
    choice,
    entry::{Field, Numeric, ValueCommand},
};
use crate::instruments::units::reading;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Am,
    Fm,
    Pm,
    Pwm,
    Ask,
    Fsk,
    Psk,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Snapshot {
    id: String,
    kind: Kind,
    source: String,
    waveform: String,
    pulse: bool,
    inverted: bool,
    suppressed: bool,
    rate_hz: f64,
    external_rate_hz: f64,
    amplitude_vpp: f64,
    frequency_hz: f64,
    phase_degrees: f64,
    depth_percent: f64,
    deviation_hz: f64,
    deviation_degrees: f64,
    width_deviation_seconds: f64,
    alternate_vpp: f64,
    hop_hz: f64,
    alternate_degrees: f64,
    maximum: f64,
    fm_limit: f64,
    pwm_limit: f64,
    sine: bool,
    external_volts: Vec<f64>,
    bits: Vec<bool>,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Command {
    FrequencyHz(f64),
    RatioPercent(f64),
    RateHz(f64),
    ExternalRateHz(f64),
    DepthPercent(f64),
    DeviationHz(f64),
    DeviationDegrees(f64),
    WidthDeviationSeconds(f64),
    DutyDeviationPercent(f64),
    AlternateVpp(f64),
    HopHz(f64),
    AlternateDegrees(f64),
    Bits(Vec<bool>),
    ExternalVolts(Vec<f64>),
    Kind(String),
    Source(String),
    Waveform(String),
    Inverted(bool),
    Suppressed(bool),
}

pub(super) fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    let external = v.source == "external";
    let levels = v.levels();
    let digital = levels.is_some();
    let excursion = v.kind == Kind::Fm && v.sine && v.frequency_hz + v.deviation_hz > v.maximum;

    let editor = Editor { id: &v.id, send };

    rsx! {
        div {
            class: "gen-section gen-source",
            div {
                class: "gen-compact gen-three",
                {source_controls(v,send,external,digital)}
                if external {
                    {
                        editor
                            .input(
                                "External rate",
                                "Sa/s",
                                v.external_rate_hz,
                                (0.002, 1e6),
                                Command::ExternalRateHz,
                            )
                    }
                } else {
                    {
                        editor
                            .input(
                                if digital { "Key rate" } else { "Modulation rate" },
                                "Hz",
                                v.rate_hz,
                                (0.002, 1e6),
                                Command::RateHz,
                            )
                    }
                }
                {editor.parameters(v)}
                if v.kind == Kind::Am {
                    label {
                        class: "gen-suppress",
                        input {
                            r#type: "checkbox",
                            checked: v.suppressed,
                            onchange: move |event| send.call(Command::Suppressed(event.checked())),
                        }
                        "Suppress carrier"
                    }
                }
            }
            if let Some([low, high]) = &levels {
                small {
                    if external {
                        "External key"
                    } else {
                        "Square key · 50% duty"
                    }
                    " · Low {low} · High {high}"
                }
            }
            if excursion {
                small {
                    "The FM excursion exceeds 25 MHz. Sine output is limited to 2 Vpp."
                }
            }
            if v.pulse {
                small {
                    "PWM varies the pulse width in both directions. Select a different carrier for other modulation types."
                }
            }
            if external {
                External {
                    digital,
                    text: v.external_text(digital),
                    send,
                }
            } else if !digital {
                if v.waveform == "noise" {
                    small {
                        "Noise · 32 held samples per modulation cycle."
                    }
                }
                if v.waveform == "arbitrary" {
                    small {
                        "One cycle uses the channel’s arbitrary samples below."
                    }
                }
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Sum {
    id: String,
    source: String,
    amplitude: f64,
    frequency_hz: f64,
    ratio_percent: f64,
    maximum: f64,
}

pub(super) fn sum(v: &Sum, send: Callback<Command>) -> Element {
    let editor = Editor { id: &v.id, send };
    let amplitude = reading(v.amplitude * v.ratio_percent / 100.0, "Vpp");
    let rate = reading(2.0 * v.frequency_hz, "Sa/s");
    rsx! {
        div {
            class: "gen-section gen-source",
            div {
                class: "gen-compact gen-three",
                {
                    choice(
                        "Sum source",
                        &v.source,
                        &[
                            ("sine", "Sine"),
                            ("square", "Square"),
                            ("ramp", "Ramp"),
                            ("noise", "Noise"),
                            ("arbitrary", "Arbitrary"),
                        ],
                        false,
                        send,
                        Command::Source,
                    )
                }
                {editor.input(
                    "Sum frequency",
                    "Hz",
                    v.frequency_hz,
                    (1e-6, v.maximum),
                    Command::FrequencyHz,
                )}
                {editor.input(
                    "Sum ratio",
                    "%",
                    v.ratio_percent,
                    (0.0, 100.0),
                    Command::RatioPercent,
                )}
            }
            small {
                "Added amplitude · {amplitude}"
                if v.source == "arbitrary" {
                    " · Uses the channel’s arbitrary samples below."
                }
                if v.source == "noise" {
                    " · Noise samples at {rate}"
                }
            }
        }
    }
}

impl Snapshot {
    fn levels(&self) -> Option<[String; 2]> {
        let (low, high, unit) = match self.kind {
            Kind::Ask => (
                self.alternate_vpp.min(self.amplitude_vpp),
                self.alternate_vpp.max(self.amplitude_vpp),
                "Vpp",
            ),
            Kind::Fsk => (self.frequency_hz, self.hop_hz, "Hz"),
            Kind::Psk => (self.phase_degrees, self.alternate_degrees, "°"),
            _ => return None,
        };
        let pair = if self.inverted {
            [high, low]
        } else {
            [low, high]
        };
        Some(pair.map(|v| reading(v, unit)))
    }

    fn external_text(&self, digital: bool) -> String {
        if digital {
            self.bits
                .iter()
                .map(|b| if *b { '1' } else { '0' })
                .collect()
        } else {
            self.external_volts
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        }
    }
}

struct Editor<'a> {
    id: &'a str,
    send: Callback<Command>,
}
impl Editor<'_> {
    fn input(
        &self,
        label: &str,
        unit: &str,
        value: f64,
        bounds: (f64, f64),
        action: fn(f64) -> Command,
    ) -> Element {
        let field = Field {
            id: format!("{}-{}", self.id, label.replace(' ', "-")),
            label: label.into(),
            unit: unit.into(),
            value: Some(value),
            min: bounds.0,
            max: bounds.1,
            disabled: false,
            compact: false,
            pulse_period: None,
        };
        let send = self.send;
        rsx! {
            Numeric {
                field,
                send: move |c: ValueCommand| {
                    if !c.unchanged {
                        send.call(action(c.value));
                    }
                },
            }
        }
    }

    fn parameters(&self, v: &Snapshot) -> Element {
        match v.kind {
            Kind::Am => self.input(
                "AM depth",
                "%",
                v.depth_percent,
                (0.0, 120.0),
                Command::DepthPercent,
            ),
            Kind::Fm => self.input(
                "Frequency deviation",
                "Hz",
                v.deviation_hz,
                (0.0, v.fm_limit),
                Command::DeviationHz,
            ),
            Kind::Pm => self.input(
                "Phase deviation",
                "°",
                v.deviation_degrees,
                (0.0, 360.0),
                Command::DeviationDegrees,
            ),
            Kind::Ask => self.input(
                "Alternate amplitude",
                "V",
                v.alternate_vpp,
                (0.0, 10.0),
                Command::AlternateVpp,
            ),
            Kind::Fsk => self.input(
                "Hop frequency",
                "Hz",
                v.hop_hz,
                (1e-6, v.maximum),
                Command::HopHz,
            ),
            Kind::Psk => self.input(
                "Alternate phase",
                "°",
                v.alternate_degrees,
                (0.0, 360.0),
                Command::AlternateDegrees,
            ),
            Kind::Pwm => {
                let scale = 100.0 * v.frequency_hz;
                rsx! {
                    {
                        self.input(
                            "Width deviation",
                            "s",
                            v.width_deviation_seconds,
                            (0.0, v.pwm_limit),
                            Command::WidthDeviationSeconds,
                        )
                    }
                    {
                        self.input(
                            "Duty deviation",
                            "%",
                            v.width_deviation_seconds * scale,
                            (0.0, v.pwm_limit * scale),
                            Command::DutyDeviationPercent,
                        )
                    }
                }
            }
        }
    }
}

fn sequence(text: &str, digital: bool) -> Option<Command> {
    if text.split(',').any(|group| group.trim().is_empty()) {
        return None;
    }
    let tokens = text.split(',').flat_map(str::split_whitespace);
    if digital {
        let bits = tokens
            .flat_map(str::bytes)
            .take(8193)
            .map(|b| match b {
                b'0' => Some(false),
                b'1' => Some(true),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?;
        (bits.len() <= 8192).then_some(Command::Bits(bits))
    } else {
        let values = tokens
            .take(8193)
            .map(|s| s.parse::<f64>().ok().filter(|n| n.abs() <= 5.0))
            .collect::<Option<Vec<_>>>()?;
        (values.len() <= 8192).then_some(Command::ExternalVolts(values))
    }
}

#[component]
fn External(digital: bool, text: String, send: Callback<Command>) -> Element {
    let mut draft = use_signal(|| None::<String>);
    use_effect(use_reactive((&digital,), move |_| draft.set(None)));
    let dirty = draft.read().is_some();
    let current = draft().unwrap_or(text);
    let valid = sequence(&current, digital).is_some();
    rsx! {
        div {
            class: "gen-samples",
            div {
                class: "gen-input",
                label {
                    if digital {
                        "External bits"
                    } else {
                        "External voltages"
                    }
                    textarea {
                        spellcheck: "false",
                        rows: 1,
                        value: "{current}",
                        aria_invalid: (!valid).to_string(),
                        oninput: move |event| draft.set(Some(event.value())),
                    }
                }
                button {
                    class: "vi-key",
                    r#type: "button",
                    disabled: !valid || !dirty,
                    onclick: move |_| {
                        let cmd = draft.peek().as_deref().and_then(|s| sequence(s, digital));
                        if let Some(cmd) = cmd {
                            draft.set(None);
                            send.call(cmd);
                        }
                    },
                    "Apply input"
                }
            }
            small {
                role: (!valid).then_some("alert"),
                "Simulated input · Enter 1–8192 "
                if digital {
                    "bits (0 or 1)"
                } else {
                    "voltages from −5 to 5 V, separated by commas or spaces"
                }
                ". Each sample is held until the next. The sequence repeats."
            }
        }
    }
}

impl Snapshot {
    pub(super) const fn phase_modulated(&self) -> bool {
        matches!(self.kind, Kind::Pm)
    }
    pub(super) fn arbitrary(&self) -> bool {
        self.source == "internal"
            && !matches!(self.kind, Kind::Ask | Kind::Fsk | Kind::Psk)
            && self.waveform == "arbitrary"
    }
}

impl Sum {
    pub(super) fn arbitrary(&self) -> bool {
        self.source == "arbitrary"
    }
}

fn source_controls(
    v: &Snapshot,
    send: Callback<Command>,
    external: bool,
    digital: bool,
) -> Element {
    let selected = match v.kind {
        Kind::Am => "am",
        Kind::Fm => "fm",
        Kind::Pm => "pm",
        Kind::Pwm => "pwm",
        Kind::Ask => "ask",
        Kind::Fsk => "fsk",
        Kind::Psk => "psk",
    };
    let polarity = if v.inverted { "negative" } else { "positive" };
    rsx! {
        label {
            "Modulation type"
            select {
                disabled: v.pulse,
                value: selected,
                onchange: move |event| send.call(Command::Kind(event.value())),
                for kind in ["am", "fm", "pm", "pwm", "ask", "fsk", "psk"] {
                    option {
                        value: kind,
                        disabled: (kind == "pwm") != v.pulse,
                        selected: selected == kind,
                        "{kind.to_uppercase()}"
                    }
                }
            }
        }
        {
            choice(
                "Modulation source",
                &v.source,
                &[("internal", "Internal"), ("external", "External")],
                false,
                send,
                Command::Source,
            )
        }
        if digital {
            {
                choice(
                    "Polarity",
                    polarity,
                    &[("positive", "Positive"), ("negative", "Negative")],
                    false,
                    send,
                    |s| Command::Inverted(s == "negative"),
                )
            }
        } else if !external {
            {
                choice(
                    "Modulation waveform",
                    &v.waveform,
                    &[
                        ("sine", "Sine"),
                        ("square", "Square"),
                        ("triangle", "Triangle"),
                        ("upRamp", "Up ramp"),
                        ("downRamp", "Down ramp"),
                        ("noise", "Noise"),
                        ("arbitrary", "Arbitrary"),
                    ],
                    false,
                    send,
                    Command::Waveform,
                )
            }
        }
    }
}
