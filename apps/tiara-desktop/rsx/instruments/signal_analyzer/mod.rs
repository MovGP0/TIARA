use super::controls::{commit_on_enter as blur_on_enter, input_element as field};
use super::controls::{key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize)]
enum SignalCommand {
    Run,
    Single,
    Clear,
    Export,
    Retry,
    Display(String),
    Trigger(String),
    Samples(u16),
    Fft(String),
    Window(String),
    Rbw(String),
    FullSpan,
    Band { center: f64, span: f64 },
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent acquisition and display flags"
)]
struct Panel {
    ready: bool,
    running: bool,
    connected: bool,
    captured: bool,
    retry: bool,
    detail: String,
    error: Option<String>,
    active: String,
    trigger: String,
    samples: u16,
    fft_size: u16,
    window: String,
    rbw: Option<u8>,
    center: f64,
    span: f64,
    band: Option<[String; 3]>,
}

mod controller;

fn render(
    view: &Panel,
    send: Callback<SignalCommand>,
    display: Element,
    rate: Element,
    trigger: Element,
) -> Element {
    use SignalCommand::{Clear, Display, Export, Fft, Retry, Run, Samples, Single, Trigger};
    let status = if !view.ready {
        "disconnected"
    } else if view.running {
        "live"
    } else {
        "stopped"
    };
    let masked = view.trigger == "mask";
    let samples = view.samples;
    rsx! {
        div { class: "bench-keys vi-summary",
            div { class: "vi-status", role: "status", "data-state": status,
                strong { "{status}" }
                span { "{view.detail}" }
            }
            {
                key(
                    if view.running { "Stop" } else { "Run" },
                    None,
                    (!view.ready || masked) && !view.running,
                    send,
                    Run,
                )
            }
            {key("Single", None, !view.ready, send, Single)}
            {key("Clear", None, !view.connected, send, Clear)}
            {key("Export CSV", None, !view.captured, send, Export)}
        }
        if let Some(error) = &view.error {
            span { role: "alert", "{error}" }
        }
        if view.retry {
            {key("Retry", None, false, send, Retry)}
        }
        div { class: "receiver sa-receiver",
            div { class: "sa-display",
                div { class: "bench-keys",
                    for name in ["Time", "Power", "History", "Density", "Mask"]
                        .into_iter()
                        .take(if masked { 5 } else { 4 })
                    {
                        {key(name, Some(view.active == name), false, send, Display(name.into()))}
                    }
                }
                {display}
            }
            fieldset { class: "receiver-bank", disabled: !view.connected,
                {rate}
                div { class: "bench-pair",
                    label {
                        "Samples"
                        input {
                            key: "{samples}",
                            r#type: "number",
                            value: "{samples}",
                            min: 32,
                            max: 1024,
                            onkeydown: |e| blur_on_enter(&e),
                            onblur: move |event| {
                                if let Some(input) = field(&event) {
                                    if let Ok(n @ 32..=1024) = input.value().parse() {
                                        send.call(Samples(n));
                                    } else {
                                        input.set_value(&samples.to_string());
                                    }
                                }
                            },
                        }
                    }
                    label {
                        "FFT size"
                        select {
                            disabled: view.rbw.is_some(),
                            value: "{view.fft_size}",
                            onchange: move |event| send.call(Fft(event.value())),
                            for n in [16, 32, 64, 128, 256, 512, 1024].into_iter().filter(|n| *n <= samples) {
                                option { selected: n == view.fft_size, "{n}" }
                            }
                        }
                    }
                }
                {band(view, send)}
                label {
                    "Trigger"
                    select {
                        value: "{view.trigger}",
                        onchange: move |e| send.call(Trigger(e.value())),
                        option { value: "auto", "Auto" }
                        option { value: "rising", "Rising" }
                        option { value: "falling", "Falling" }
                        option { value: "mask", "Frequency mask" }
                    }
                }
                {trigger}
                {slot("leads")}
            }
        }
    }
}

fn text(e: &FormEvent, name: &str) -> Option<String> {
    match e.get_first(name)? {
        FormValue::Text(value) => Some(value),
        FormValue::File(_) => None,
    }
}

fn band(view: &Panel, send: Callback<SignalCommand>) -> Element {
    use SignalCommand::{Band, FullSpan, Rbw, Window};
    let largest = 1u16 << view.samples.ilog2();
    let count = if view.window == "rectangular" { 1 } else { 6 };
    let selected = view.rbw.map_or_else(String::new, |n| n.to_string());
    rsx! {
        div { class: "bench-pair",
            label {
                "FFT window"
                select {
                    value: "{view.window}",
                    onchange: move |e| send.call(Window(e.value())),
                    option { value: "rectangular", "Rectangular" }
                    option { value: "hann", "Hann" }
                    option { value: "flatTop", "Flat top" }
                    option { value: "blackmanHarris", "Blackman–Harris" }
                    option { value: "gaussian", "Gaussian" }
                    option { value: "kaiser", "Kaiser" }
                }
            }
            label {
                "RBW preset"
                select {
                    value: "{selected}",
                    onchange: move |e| send.call(Rbw(e.value())),
                    option { value: "", "Manual" }
                    for i in (0..count).take_while(|i| largest >> i >= 16) {
                        option { value: "{i+1}", selected: view.rbw == Some(i + 1),
                            "RBW{i+1} · {largest>>i} pt"
                        }
                    }
                }
            }
        }
        form {
            class: "sa-fields",
            onsubmit: move |e| {
                e.prevent_default();
                if let Some(center) = text(&e, "center").and_then(|v| v.parse().ok())
                    && let Some(span) = text(&e, "span").and_then(|v| v.parse().ok())
                {
                    send.call(Band { center, span });
                }
            },
            div { class: "bench-pair",
                label {
                    "Center (Hz)"
                    input {
                        name: "center",
                        value: "{view.center}",
                        r#type: "number",
                        step: "any",
                        min: 0,
                        required: true,
                    }
                }
                label {
                    "Span (Hz)"
                    input {
                        name: "span",
                        value: "{view.span}",
                        r#type: "number",
                        step: "any",
                        min: 0,
                        required: true,
                    }
                }
            }
            div { class: "bench-pair",
                button { class: "vi-key", r#type: "submit", "Set band" }
                {key("Full span", None, false, send, FullSpan)}
            }
        }
        if let Some([rbw, bin, limit]) = &view.band {
            div { class: "sa-readout",
                span {
                    "RBW "
                    b { "{rbw}" }
                }
                span {
                    "Bin "
                    b { "{bin}" }
                }
                span {
                    "Nyquist "
                    b { "{limit}" }
                }
            }
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mask {
    start_hz: f64,
    stop_hz: f64,
    upper: Option<[f64; 2]>,
    lower: Option<[f64; 2]>,
    criterion: String,
}
#[component]
fn MaskEditor(view: Mask, send: Callback<Mask>) -> Element {
    mask(&view, send)
}

fn mask(view: &Mask, send: Callback<Mask>) -> Element {
    let mut enabled = use_signal(|| [view.upper.is_some(), view.lower.is_some()]);
    rsx! {
        form {
            class: "sa-fields sa-mask",
            onsubmit: move |e| {
                e.prevent_default();
                let number = |name: &str| text(&e, name)?.parse().ok();
                let pair = |name: &str| Some([
                    number(&format!("{name}0"))?,
                    number(&format!("{name}1"))?,
                ]);
                if let (Some(start_hz), Some(stop_hz), Some(criterion)) = (
                    number("start"),
                    number("stop"),
                    text(&e, "criterion"),
                ) {
                    send.call(Mask {
                        start_hz,
                        stop_hz,
                        criterion,
                        upper: pair("upper"),
                        lower: pair("lower"),
                    });
                }
            },
            div { class: "bench-pair",
                label {
                    "Start (Hz)"
                    input {
                        r#type: "number",
                        name: "start",
                        min: 0,
                        step: "any",
                        required: true,
                        value: "{view.start_hz}",
                    }
                }
                label {
                    "Stop (Hz)"
                    input {
                        r#type: "number",
                        name: "stop",
                        min: 0,
                        step: "any",
                        required: true,
                        value: "{view.stop_hz}",
                    }
                }
            }
            for (i, (name, label, values)) in [
                ("upper", "Upper", view.upper.unwrap_or([0.1; 2])),
                ("lower", "Lower", view.lower.unwrap_or([0.01; 2])),
            ]
                .into_iter()
                .enumerate()
            {
                div {
                    label { class: "sa-switch",
                        input {
                            r#type: "checkbox",
                            checked: enabled()[i],
                            onchange: move |e| enabled.write()[i] = e.checked(),
                        }
                        "{label} mask (V RMS)"
                    }
                    div { class: "bench-pair",
                        for (j, point) in ["start", "stop"].into_iter().enumerate() {
                            input {
                                aria_label: "{label} {point}",
                                r#type: "number",
                                disabled: !enabled()[i],
                                name: "{name}{j}",
                                min: 0,
                                required: true,
                                step: "any",
                                value: "{values[j]}",
                            }
                        }
                    }
                }
            }
            label {
                "Criterion"
                select { name: "criterion", value: "{view.criterion}",
                    option { value: "inside", "Inside" }
                    option { value: "outside", "Outside" }
                    option { value: "enter", "Enter" }
                    option { value: "leave", "Leave" }
                    option { value: "enterLeave", "Enter then leave" }
                    option { value: "leaveEnter", "Leave then enter" }
                }
            }
            button {
                class: "vi-key",
                r#type: "submit",
                disabled: enabled() == [false, false],
                "Apply mask"
            }
        }
    }
}
mod data;
mod history;
mod inspection;
mod plots;
