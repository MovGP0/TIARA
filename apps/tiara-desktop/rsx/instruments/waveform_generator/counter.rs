use super::{
    choice,
    entry::{Field, Numeric, ValueCommand},
    key, slot,
};
use crate::instruments::units::reading;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    region: String,
    active: bool,
    connected: bool,
    legacy: bool,
    disabled: bool,
    state: State,
    panel: Option<Panel>,
    gate: Option<f64>,
    gate_seconds: Option<f64>,
    level_volts: f64,
    sensitivity_percent: f64,
    applied: Applied,
    measure: String,
    coupling: String,
    hf_suppression: bool,
    statistics: bool,
    display: String,
}

const PRESETS: [f64; 5] = [0.00131, 0.01048, 0.1667, 1.342, 10.73];

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum State {
    Off,
    Run,
    Single,
    Stop,
}
impl State {
    const fn title(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Run => "Run",
            Self::Single => "Single",
            Self::Stop => "Stop",
        }
    }
}

#[derive(Deserialize)]
struct Panel {
    reading: Option<Sample>,
    statistics: Option<Statistics>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Applied {
    measure: Measure,
    gate_seconds: Option<f64>,
    statistics: bool,
    display: Display,
}
#[derive(Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Display {
    Digital,
    Curve,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sample {
    frequency_hz: f64,
    period_seconds: f64,
    duty_percent: f64,
    positive_seconds: f64,
    negative_seconds: f64,
}
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
enum Measure {
    Frequency,
    Period,
    Duty,
    PositiveWidth,
    NegativeWidth,
}
impl Measure {
    const fn title(self) -> &'static str {
        match self {
            Self::Frequency => "Frequency",
            Self::Period => "Period",
            Self::Duty => "Duty cycle",
            Self::PositiveWidth => "Positive width",
            Self::NegativeWidth => "Negative width",
        }
    }
    const fn metric(self, s: &Sample) -> f64 {
        match self {
            Self::Frequency => s.frequency_hz,
            Self::Period => s.period_seconds,
            Self::Duty => s.duty_percent,
            Self::PositiveWidth => s.positive_seconds,
            Self::NegativeWidth => s.negative_seconds,
        }
    }
    fn format(self, value: f64) -> String {
        match self {
            Self::Frequency => reading(value, "Hz"),
            Self::Duty => {
                let percent = format!("{value:.5e}").parse::<f64>().unwrap_or(value);
                format!("{percent} %")
            }
            _ => reading(value, "s"),
        }
    }
}
#[derive(Deserialize, Default)]
struct Statistics {
    count: u64,
    min: f64,
    max: f64,
    mean: f64,
    deviation: f64,
    history: Vec<f64>,
}
impl Statistics {
    fn rows(&self, measure: Measure) -> [(&'static str, String); 5] {
        let text = |n| {
            if self.count == 0 {
                "—".into()
            } else {
                measure.format(n)
            }
        };
        [
            ("Count", self.count.to_string()),
            ("Minimum", text(self.min)),
            ("Maximum", text(self.max)),
            ("Mean", text(self.mean)),
            ("Standard deviation", text(self.deviation)),
        ]
    }

    fn trend(&self, measure: Measure) -> Option<Trend> {
        let count = u32::try_from(self.history.len()).ok()?;
        let min = self.history.iter().copied().reduce(f64::min)?;
        let max = self.history.iter().copied().reduce(f64::max)?;
        let single = count == 1;
        let points = (0..count)
            .zip(&self.history)
            .map(|(i, value)| {
                let x = if single {
                    180.0
                } else {
                    4.0 + 352.0 * f64::from(i) / f64::from(count - 1)
                };
                let y = if max > min {
                    68.0 - 64.0 * (value - min) / (max - min)
                } else {
                    36.0
                };
                format!("{x},{y}")
            })
            .collect::<Vec<_>>()
            .join(" ");
        let suffix = if single { "" } else { "s" };
        let label = format!(
            "{} · {count} sample{suffix} · {} to {}",
            measure.title(),
            measure.format(min),
            measure.format(max)
        );
        Some(Trend {
            label,
            points,
            single,
        })
    }
}

struct Trend {
    label: String,
    points: String,
    single: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum CounterCommand {
    Counter(&'static str),
    CounterPatch(Patch),
    Reapply(Patch),
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Patch {
    Measure(String),
    GateSeconds(Option<f64>),
    LevelVolts(f64),
    SensitivityPercent(f64),
    Coupling(String),
    HfSuppression(bool),
    Statistics(bool),
    Display(String),
}

crate::instrument_view!(WaveformCounter, Snapshot, CounterCommand, render);

fn stats(v: &Snapshot) -> Element {
    let title = v.applied.measure.title();
    let empty = Statistics::default();
    let data = v
        .panel
        .as_ref()
        .and_then(|p| p.statistics.as_ref())
        .unwrap_or(&empty);
    let rows = data.rows(v.applied.measure);
    rsx! {
        div {
            class: "gen-counter-stats",
            for (name, value) in rows {
                div {
                    small {
                        "{name}"
                    }
                    output {
                        aria_live: "off",
                        aria_label: "{name}",
                        "{value}"
                    }
                }
            }
            if v.applied.display == Display::Curve {
                if let Some(trend) = data.trend(v.applied.measure) {
                    div {
                        class: "gen-counter-curve",
                        small {
                            "{trend.label}"
                        }
                        svg {
                            role: "img",
                            "aria-label": "Counter trend",
                            view_box: "0 0 360 72",
                            preserve_aspect_ratio: "none",
                            title {
                                "{title} · oldest to newest"
                            }
                            if trend.single {
                                circle {
                                    cx: "180",
                                    cy: "36",
                                    r: "3",
                                }
                            } else {
                                polyline {
                                    points: "{trend.points}",
                                }
                            }
                        }
                    }
                } else {
                    small {
                        "Waiting for a reading to plot."
                    }
                }
            }
        }
    }
}

fn settings(v: &Snapshot, custom: Signal<bool>, send: Callback<CounterCommand>) -> Element {
    let measures = &[
        ("frequency", "Frequency"),
        ("period", "Period"),
        ("duty", "Duty cycle"),
        ("positiveWidth", "Positive width"),
        ("negativeWidth", "Negative width"),
    ];
    rsx! {
        fieldset {
            class: "gen-two gen-compact",
            disabled: v.disabled,
            {
                choice(
                    "Counter measure",
                    &v.measure,
                    measures,
                    false,
                    send,
                    |s| CounterCommand::CounterPatch(Patch::Measure(s)),
                )
            }
            {gate_settings(v,custom,send)}
            {
                choice(
                    "Counter coupling",
                    &v.coupling,
                    &[("ac", "AC"), ("dc", "DC")],
                    false,
                    send,
                    |s| CounterCommand::CounterPatch(Patch::Coupling(s)),
                )
            }
            label {
                class: "gen-suppress",
                title: "Filter high-frequency interference on signals below 250 kHz",
                input {
                    r#type: "checkbox",
                    checked: v.hf_suppression,
                    onchange: move |event| {
                        send.call(CounterCommand::CounterPatch(Patch::HfSuppression(event.checked())));
                    },
                }
                "HF suppression"
            }
            {counter_field(v,send,"Trigger level", "V", Some(v.level_volts), (-2.5, 2.5), Patch::LevelVolts)}
            {
                counter_field(v,send,
                    "Trigger sensitivity",
                    "%",
                    Some(v.sensitivity_percent),
                    (0.0, 100.0),
                    Patch::SensitivityPercent,
                )
            }
            label {
                class: "gen-suppress",
                input {
                    r#type: "checkbox",
                    checked: v.statistics,
                    onchange: move |event| {
                        send.call(CounterCommand::CounterPatch(Patch::Statistics(event.checked())));
                    },
                }
                "Statistics"
            }
            {
                choice(
                    "Statistics display",
                    &v.display,
                    &[("digital", "Digital"), ("curve", "Curve")],
                    !v.statistics,
                    send,
                    |s| CounterCommand::CounterPatch(Patch::Display(s)),
                )
            }
        }
    }
}

fn render(v: &Snapshot, send: Callback<CounterCommand>) -> Element {
    let mut expanded = use_signal(|| None::<bool>);
    let open = expanded().unwrap_or(v.active);
    let mut custom = use_signal(|| false);
    let connected = v.connected;

    let state = v.state.title();

    rsx! {
        section {
            class: "gen-counter",
            aria_label: "Input counter",
            div {
                class: "gen-counter-head",
                button {
                    r#type: "button",
                    class: "vi-key",
                    aria_pressed: v.active.to_string(),
                    aria_expanded: open.to_string(),
                    aria_controls: "{v.region}",
                    onclick: move |_| {
                        let closing = expanded.peek().unwrap_or(open);
                        expanded.set(Some(!closing));
                        custom.set(false);
                        if connected {
                            send.call(CounterCommand::Counter(if closing { "off" } else { "run" }));
                        }
                    },
                    span {
                        class: "vi-lamp",
                        aria_hidden: "true",
                    }
                    "Counter"
                }
                output {
                    aria_label: "Counter state",
                    "data-active": v.active.to_string(),
                    "{state}"
                }
                output {
                    aria_label: "Counter input",
                    if v.connected {
                        "Connected"
                    } else {
                        "Disconnected"
                    }
                }
            }
            if open {
                div {
                    id: "{v.region}",
                    class: "gen-counter-body",
                    if v.legacy {
                        small {
                            "This generator has no counter terminals. Place a new generator for CNT+ and CNT−."
                        }
                    } else {
                        div {
                            class: "gen-two",
                            {slot("leads")}
                        }
                    }
                    if !v.connected && !v.legacy {
                        small {
                            "Connect both counter leads to distinct nodes, then select Run or Single."
                        }
                    }
                    {readout(v)}
                    div {
                        class: "gen-row",
                        for (action, label) in [("run", "Run"), ("single", "Single"), ("stop", "Stop")] {
                            {
                                key(
                                    label,
                                    Some(state == label),
                                    !v.connected || state == label || (action == "stop" && !v.active),
                                    send,
                                    CounterCommand::Counter(action),
                                )
                            }
                        }
                        {
                            key(
                                "Clear",
                                None,
                                !v.connected || !v.statistics,
                                send,
                                CounterCommand::Counter("clear"),
                            )
                        }
                    }
                    {settings(v, custom, send)}
                }
            }
        }
    }
}

fn readout(v: &Snapshot) -> Element {
    // A pending selection must never relabel the last acknowledged gate.
    let measure = v.applied.measure;
    let sample = v.panel.as_ref().and_then(|p| p.reading.as_ref());
    let output = sample.map_or_else(|| "—".into(), |s| measure.format(measure.metric(s)));
    let prefix = if v.applied.gate_seconds.is_none() {
        "Auto · "
    } else {
        ""
    };
    let gate = v
        .gate
        .or(v.applied.gate_seconds)
        .map_or_else(|| "—".into(), |n| reading(n, "s"));
    let title = measure.title();
    rsx! {
        div {
            class: "gen-counter-screen",
            div {
                small {
                    "{title}"
                }
                output {
                    aria_live: "off",
                    aria_label: "Counter reading",
                    "{output}"
                }
            }
            div {
                small {
                    "Gate"
                }
                output {
                    aria_live: "off",
                    aria_label: "Counter gate",
                    "{prefix}{gate}"
                }
            }
            if v.connected && v.active && sample.is_none() {
                small {
                    if v.state == State::Stop {
                        "No complete measurement"
                    } else {
                        "Waiting for a complete cycle"
                    }
                }
            }
            if v.applied.statistics {
                {stats(v)}
            }
        }
    }
}

fn gate_settings(
    v: &Snapshot,
    mut custom: Signal<bool>,
    send: Callback<CounterCommand>,
) -> Element {
    let preset = match v.gate_seconds {
        _ if custom() => "custom".into(),
        None => "auto".into(),
        Some(n) if PRESETS.contains(&n) => n.to_string(),
        Some(_) => "custom".into(),
    };
    let presets = std::iter::once(("auto".to_owned(), "Auto".to_owned()))
        .chain(PRESETS.map(|n| (n.to_string(), reading(n, "s"))))
        .chain([("custom".into(), "Custom".into())]);
    rsx! {
        label {
            "Gate time"
            select {
                value: "{preset}",
                onchange: move |event| {
                    let value = event.value();
                    custom.set(value == "custom");
                    let gate = match value.as_str() {
                        "custom" => return,
                        "auto" => None,
                        _ => {
                            let Ok(n) = value.parse() else { return };
                            Some(n)
                        }
                    };
                    send.call(CounterCommand::CounterPatch(Patch::GateSeconds(gate)));
                },
                for (id, label) in presets {
                    option {
                        value: "{id}",
                        selected: id == preset,
                        "{label}"
                    }
                }
            }
        }
        if preset == "custom" {
            {
                counter_field(v,send,
                    "Custom gate",
                    "s",
                    v.gate_seconds,
                    (0.001, 100.0),
                    |n| Patch::GateSeconds(Some(n)),
                )
            }
            small {
                class: "gen-note",
                "Enter 1 ms to 100 s."
            }
        }
    }
}

fn counter_field(
    v: &Snapshot,
    send: Callback<CounterCommand>,
    label: &str,
    unit: &str,
    value: Option<f64>,
    (min, max): (f64, f64),
    patch: fn(f64) -> Patch,
) -> Element {
    let field = Field {
        id: format!("{}-{}", v.region, label.replace(' ', "-")),
        label: label.into(),
        unit: unit.into(),
        value,
        min,
        max,
        disabled: v.disabled,
        compact: false,
        pulse_period: None,
    };
    rsx! {
        Numeric {
            field,
            send: move |c: ValueCommand| {
                let change = patch(c.value);
                send.call(
                    if c.unchanged {
                        CounterCommand::Reapply(change)
                    } else {
                        CounterCommand::CounterPatch(change)
                    },
                );
            },
        }
    }
}
