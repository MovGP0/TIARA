use super::{key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Shape {
    Sine,
    Square,
    Pulse,
    Ramp,
    Arbitrary,
    Noise,
    Harmonic,
    Dc,
}
impl Shape {
    const ALL: [(Self, &'static str); 8] = [
        (Self::Sine, "Sine"),
        (Self::Square, "Square"),
        (Self::Pulse, "Pulse"),
        (Self::Ramp, "Ramp"),
        (Self::Arbitrary, "Arbitrary"),
        (Self::Noise, "Noise"),
        (Self::Harmonic, "Harmonic"),
        (Self::Dc, "DC"),
    ];
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
enum Mode {
    Continuous,
    Sweep,
    Burst,
    Modulation,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    shape: Shape,
    mode: Mode,
    disabled: bool,
    coupled: bool,
    summed: bool,
    can_sum: bool,
    blocked: Vec<Shape>,
    point: bool,
    rate: f64,
    duration: String,
    load: bool,
    samples: Option<String>,
    count: usize,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
enum Command {
    Shape(Shape),
    Mode(Mode),
    Sum { enabled: bool },
    LoadOhms(Option<u32>),
    DutyPercent(u8),
    SampleRateHz(Option<f64>),
    Samples(Vec<f64>),
}

crate::instrument_view!(WaveformControls, Snapshot, Command, render);

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    let periodic = !matches!(v.shape, Shape::Dc | Shape::Noise);
    let only = v.coupled || !periodic || v.shape == Shape::Harmonic || v.point;
    let high_z = !v.load;
    let rate = v.rate.min(60e6);
    rsx! {
        fieldset { disabled:v.disabled,
            div { class:"gen-row gen-shapes",
                for (shape, label) in Shape::ALL {
                    {key(label,Some(v.shape == shape),v.blocked.contains(&shape),send,Command::Shape(shape))}
                }
            }
            div { class:"gen-row gen-modes",
                {key("Continuous",Some(v.mode == Mode::Continuous),false,send,Command::Mode(Mode::Continuous))}
                {key("Sweep",Some(v.mode == Mode::Sweep),only || v.shape == Shape::Pulse,send,Command::Mode(Mode::Sweep))}
                {key("Burst",Some(v.mode == Mode::Burst),only && v.shape != Shape::Noise,send,Command::Mode(Mode::Burst))}
                {key("Modulation",Some(v.mode == Mode::Modulation),only,send,Command::Mode(Mode::Modulation))}
                {key("Sum",Some(v.summed),!v.can_sum,send,Command::Sum{enabled:!v.summed})}
            }
            if matches!(v.mode, Mode::Sweep | Mode::Burst) { {slot("timing")} }
            if v.mode == Mode::Modulation { {slot("modulation")} }
            if v.summed { {slot("sum")} }
            if v.shape == Shape::Arbitrary {
                div { class:"gen-section",
                    div { class:"gen-compact gen-two",
                        label { "Arbitrary timing"
                            select { disabled:v.coupled, value:if v.point { "sampleRate" } else { "frequency" },
                                onchange:move |event| send.call(Command::SampleRateHz((event.value()=="sampleRate").then_some(rate))),
                                option { value:"frequency",selected:!v.point,disabled:v.count>8192, "Frequency" }
                                option { value:"sampleRate",selected:v.point,disabled:v.coupled, "Sample rate" }
                            }
                        }
                        {slot("sampleRate")}
                    }
                    small {
                        if v.point { "Hold each sample · {v.duration} per cycle" } else { "Interpolate between samples over one period." }
                        if v.count > 8192 { " Apply 8192 or fewer points to return to frequency timing." }
                    }
                }
            }
            div { class:"gen-fields",
                if periodic { {slot("frequency")} }
                if v.shape != Shape::Dc { {slot("amplitude")} }
                {slot("offset")}
                if periodic { {slot("phase")} }
                if matches!(v.shape, Shape::Ramp | Shape::Square) { {slot("duty")} }
                if v.shape == Shape::Ramp { {key("Triangle · 50%",None,false,send,Command::DutyPercent(50))} }
                if v.mode == Mode::Sweep { {slot("stop")} {slot("sweepTime")} }
            }
            div { class:"gen-compact gen-four",
                if v.shape != Shape::Dc { {slot("high")} {slot("low")} }
                if periodic { {slot("rms")} {slot("dbm")} {slot("period")} }
                label { "Output load"
                    select { value:if high_z { "high" } else { "finite" },
                        onchange:move |event| send.call(Command::LoadOhms((event.value()=="finite").then_some(50))),
                        option { value:"high", selected:high_z, "High Z" }
                        option { value:"finite", selected:!high_z, "Resistive" }
                    }
                }
                if v.load { {slot("load")} }
                if v.shape == Shape::Noise { {slot("noise")} }
                if periodic {
                    small { class:"gen-note",
                        if v.mode == Mode::Modulation || v.summed { "Carrier RMS and dBm only." }
                        else if high_z { "dBm needs a resistive load." } else { "AC RMS at set load." }
                    }
                }
            }
            if v.shape == Shape::Noise { small { "Repeatable noise at 50 MSa/s · The Vpp range is centered on the offset." } }
            if v.shape == Shape::Pulse {
                div { class:"gen-section",
                    div { class:"gen-compact gen-four", {slot("pulse")} }
                    small { "Width at 50% · Rise 10–90% · Fall 90–10% · Each edge ≤ 62.5% of width" }
                }
            }
            if v.shape == Shape::Harmonic { {slot("orders")} }
            if let Some(text) = &v.samples {
                Samples { text: text.clone(), limit:if v.shape == Shape::Arbitrary && !v.point {8192} else {16384}, send }
            }
        }
    }
}

#[component]
fn Samples(text: String, limit: usize, send: Callback<Command>) -> Element {
    let mut draft = use_signal(|| None::<String>);
    let current = draft.read();
    let value = current.as_deref().unwrap_or(&text);
    let tokens = value
        .split(',')
        .flat_map(|group| {
            let group = group.trim();
            group
                .is_empty()
                .then_some("")
                .into_iter()
                .chain(group.split_whitespace())
        })
        .collect::<Vec<_>>();
    let count = tokens.len();
    let samples = tokens
        .iter()
        .map(|text| text.parse::<f64>())
        .collect::<Result<Vec<_>, _>>()
        .ok()
        .filter(|data| (8..=limit).contains(&count) && data.iter().all(|v| v.abs() <= 1.0));
    let invalid = samples.is_none();
    rsx! {
        div { class:"gen-samples",
            label { "Arbitrary samples"
                textarea { rows:"2", value, spellcheck:"false", aria_invalid:invalid.to_string(), oninput:move |event| draft.set(Some(event.value())) }
            }
            div { class:"gen-row",
                small { role:invalid.then_some("alert"), "{count} points · Enter 8–{limit} values from −1 to 1 separated by spaces or commas." }
                button { class:"vi-key", r#type:"button", disabled:invalid || current.is_none(),
                    onclick:move |_| if let Some(values) = samples.clone() { send.call(Command::Samples(values)); draft.set(None); },
                    "Apply samples"
                }
            }
        }
    }
}
