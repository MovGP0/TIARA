use super::{blur_on_enter, field, key};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize)]
pub(super) enum InspectCommand {
    Couple(bool),
    Clear,
    Persistence(Option<f64>),
    Impedance(f64),
    View(String),
    Trace(f64),
    Seconds(f64),
    Marker(f64),
    Bin(f64),
}

#[derive(Deserialize)]
pub(super) struct Trace {
    pub index: u32,
    pub count: u32,
    pub seconds: f64,
}
#[derive(Deserialize)]
pub(super) struct Power {
    pub watts: String,
    pub dbm: String,
    pub energy: String,
    pub rms: Option<String>,
    pub trace: Trace,
}
#[derive(Deserialize)]
#[serde(tag = "type")]
pub(super) enum Inspector {
    Empty,
    History {
        trace: Trace,
        time: String,
        marker: u32,
        bin: u32,
        bins: u32,
        coupled: bool,
        at: String,
        value: String,
    },
    Power {
        view: String,
        impedance: f64,
        power: Option<Power>,
    },
    Density {
        cells: usize,
        peak: u32,
        active: bool,
        seconds: Option<f64>,
    },
    Mask {
        hint: String,
        upper: Option<String>,
        lower: Option<String>,
    },
}

pub(super) struct Charts {
    pub history: Element,
    pub spectrum: Element,
    pub timeline: Element,
    pub time: Element,
}

fn number(
    label: &str,
    value: f64,
    min: f64,
    max: Option<f64>,
    whole: bool,
    send: Callback<InspectCommand>,
    make: fn(f64) -> InspectCommand,
) -> Element {
    rsx! {
        label {
            "{label}"
            input {
                r#type: "number",
                value: "{value}",
                min: "{min}",
                max: max.map(|n| n.to_string()),
                step: if whole { "1" } else { "any" },
                required: true,
                onkeydown: |e| blur_on_enter(&e),
                onblur: move |event| {
                    if let Some(input) = field(&event) {
                        let n = input.value_as_number();
                        if n.is_finite() && n >= min && max.is_none_or(|m| n <= m)
                            && (!whole || n.fract() == 0.0) && n.to_bits() != value.to_bits()
                        {
                            send.call(make(n));
                        }
                        input.set_value(&value.to_string());
                    }
                },
            }
        }
    }
}

fn trace_fields(trace: &Trace, send: Callback<InspectCommand>) -> Element {
    rsx! {
        div { class: "bench-pair",
            {
                number(
                    "Trace number",
                    trace.index.into(),
                    1.0,
                    Some(trace.count.into()),
                    true,
                    send,
                    InspectCommand::Trace,
                )
            }
            {
                number(
                    "Trace time (s)",
                    trace.seconds,
                    0.0,
                    Some(9_007.199_254_740_99),
                    false,
                    send,
                    InspectCommand::Seconds,
                )
            }
        }
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "Each inspector variant maps directly to its RSX view"
)]
pub(super) fn render(view: &Inspector, send: Callback<InspectCommand>, charts: Charts) -> Element {
    use InspectCommand::{Bin, Clear, Couple, Impedance, Marker, Persistence, View};
    match view {
        Inspector::Empty => {
            rsx! {div {class:"receiver-screen","Acquire a record to inspect traces."}}
        }
        Inspector::History {
            trace,
            time,
            marker,
            bin,
            bins,
            coupled,
            at,
            value,
        } => rsx! {
            div { class: "receiver-screen",
                div { class: "receiver-row",
                    b { "Trace {trace.index} of {trace.count}" }
                    span { "{time} · Newest at top" }
                }
                {charts.history}
                {trace_fields(trace, send)}
                {charts.spectrum}
                div { class: "receiver-row",
                    strong { "Z{marker} · {at}" }
                    span { "{value}" }
                }
                div { class: "sa-trace-fields",
                    {
                        number(
                            "Marker bin",
                            (*bin).into(),
                            0.0,
                            Some(bins.saturating_sub(1).into()),
                            true,
                            send,
                            Bin,
                        )
                    }
                    {
                        number(
                            "Marker Z",
                            (*marker).into(),
                            1.0,
                            Some(trace.count.into()),
                            true,
                            send,
                            Marker,
                        )
                    }
                    label { class: "sa-switch",
                        input {
                            r#type: "checkbox",
                            checked: *coupled,
                            onchange: move |e| send.call(Couple(e.checked())),
                        }
                        "Couple marker"
                    }
                }
            }
        },
        Inspector::Density {
            cells,
            peak,
            active,
            seconds,
        } => rsx! {
            div { class: "receiver-screen",
                div { class: "receiver-row",
                    b { "Density" }
                    span { "{cells} cells · Max {peak} hits" }
                }
                if *active {
                    {charts.spectrum}
                } else {
                    p { "Acquire a record to build the density map." }
                }
                div { class: "sa-legend",
                    "Rare"
                    i {}
                    "Frequent"
                }
                div { class: "sa-trace-fields",
                    label { class: "sa-switch",
                        input {
                            r#type: "checkbox",
                            checked: seconds.is_none(),
                            onchange: move |e| send.call(Persistence((!e.checked()).then_some(0.01))),
                        }
                        "Infinite"
                    }
                    if let Some(value) = seconds {
                        {
                            number(
                                "Persistence (s)",
                                *value,
                                1e-12,
                                None,
                                false,
                                send,
                                |v| Persistence(Some(v)),
                            )
                        }
                    }
                    {key("Clear density", None, false, send, Clear)}
                }
                small { "Changing persistence clears previous hits. Stop freezes fading." }
            }
        },
        Inspector::Mask { hint, upper, lower } => rsx! {
            div { class: "receiver-screen sa-event",
                div { class: "receiver-row",
                    b { "Frequency mask" }
                    span { "{hint}" }
                }
                {charts.spectrum}
                div { class: "receiver-row",
                    if let Some(text) = upper {
                        strong { "Upper ≥ {text}" }
                    }
                    if let Some(text) = lower {
                        em { "Lower ≤ {text}" }
                    }
                }
                small {
                    "Contact at any bin counts as inside. Either mask can trigger. Single retains the first matching FFT frame."
                }
                {charts.time}
            }
        },
        Inspector::Power {
            view,
            impedance,
            power,
        } => rsx! {
            div { class: "receiver-screen sa-power",
                div { class: "bench-pair",
                    label {
                        "Power view"
                        select {
                            value: "{view}",
                            onchange: move |event| send.call(View(event.value())),
                            option { value: "power", "Power vs time" }
                            option { value: "spectrum", "Power + spectrum" }
                            option { value: "spectrogram", "Power + spectrogram" }
                        }
                    }
                    {
                        number(
                            "Reference impedance (Ω)",
                            *impedance,
                            f64::from_bits(1),
                            None,
                            false,
                            send,
                            Impedance,
                        )
                    }
                }
                if let Some(row) = power {
                    {charts.timeline}
                    div { class: "sa-power-values",
                        b { "{row.watts}" }
                        strong { "{row.dbm} dBm" }
                        span { "{row.energy}" }
                        if let Some(rms) = &row.rms {
                            span { "{rms} RMS" }
                        }
                    }
                    {trace_fields(&row.trace, send)}
                    if view == "spectrogram" {
                        {charts.history}
                    }
                    if view != "power" {
                        {charts.spectrum}
                    }
                } else {
                    p { "Acquire a signal to measure average power." }
                }
                small {
                    "Full-band RMS² / R, including DC. The reference resistance does not load the circuit."
                }
            }
        },
    }
}
