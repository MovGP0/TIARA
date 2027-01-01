use super::controls::{commit_on_enter, input_element};
use super::controls::{key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent panel control states"
)]
struct Snapshot {
    state: String,
    detail: String,
    error: Option<String>,
    retry: bool,
    disabled: bool,
    normalize: bool,
    tab: String,
    parameter: String,
    format: String,
    aperture: Option<u32>,
    points: u32,
    logarithmic: bool,
    segmented: bool,
}

#[derive(Clone, Serialize)]
enum Command {
    Sweep,
    Normalize,
    Reset,
    Retry,
    Tab(&'static str),
    Parameter(String),
    Format(String),
    Aperture(f64),
    Points(f64),
    Log(bool),
}

fn choice(
    label: &str,
    current: &str,
    items: &[(&str, &str)],
    disabled: bool,
    block_swr: bool,
    change: impl Fn(String) + 'static,
) -> Element {
    rsx! {
        label {
            "{label}"
            select { disabled, onchange: move |e| change(e.value()),
                for &(id, name) in items {
                    option {
                        value: id,
                        selected: current == id,
                        disabled: block_swr && id == "swr",
                        "{name}"
                    }
                }
            }
        }
    }
}

fn number(
    label: &str,
    value: f64,
    range: Option<(f64, f64)>,
    integer: bool,
    disabled: bool,
    edit: impl Fn(f64) + Copy + 'static,
) -> Element {
    rsx! {
        label {
            "{label}"
            for id in [format!("{label}:{value}")] {
                input {
                    key: "{id}",
                    r#type: "number",
                    disabled,
                    initial_value: "{value}",
                    step: if integer { "1" } else { "any" },
                    min: range.map(|r| r.0.to_string()),
                    max: range.map(|r| r.1.to_string()),
                    onkeydown: move |e| commit_on_enter(&e),
                    onblur: move |e| {
                        if let Some(input) = input_element(&e) {
                            let n = input.value_as_number();
                            if n.is_finite() && (!integer || n.fract() == 0.)
                                && range.is_none_or(|(lo, hi)| (lo..=hi).contains(&n))
                            {
                                edit(n);
                            } else {
                                input.set_value(&value.to_string());
                            }
                        }
                    },
                }
            }
        }
    }
}

fn display_options(s: &Snapshot, send: Callback<Command>) -> Element {
    let reflection = matches!(s.parameter.as_str(), "s11" | "s22");
    rsx! {
        div { class: "bench-pair",
            {
                choice(
                    "Parameter",
                    &s.parameter,
                    &[
                        ("s11", "S11"),
                        ("s21", "S21"),
                        ("s12", "S12"),
                        ("s22", "S22"),
                        ("transfer", "Transfer"),
                    ],
                    false,
                    false,
                    move |v| send.call(Command::Parameter(v)),
                )
            }
            {
                choice(
                    "Display",
                    &s.format,
                    &[
                        ("magnitude", "Magnitude"),
                        ("phase", "Phase"),
                        ("unwrapped", "Unwrapped"),
                        ("delay", "Group delay"),
                        ("swr", "SWR"),
                        ("polar", "Polar"),
                        ("smith", "Smith"),
                        ("bode", "Bode"),
                    ],
                    false,
                    !reflection,
                    move |v| send.call(Command::Format(v)),
                )
            }
        }
        if s.format == "delay" {
            {
                number(
                    "Aperture (points)",
                    s.aperture.unwrap_or(11).into(),
                    Some((2., 1601.)),
                    true,
                    false,
                    move |v| send.call(Command::Aperture(v)),
                )
            }
        }
    }
}
fn render(s: &Snapshot, send: Callback<Command>) -> Element {
    let busy = s.state == "live";
    rsx! {
        div { class: "bench-keys vi-summary",
            div {
                class: "vi-status",
                role: "status",
                "data-state": s.state.as_str(),
                strong { "{s.state}" }
                span { "{s.detail}" }
            }
            {
                key(
                    if busy { "Sweeping" } else { "Sweep" },
                    None,
                    s.state != "stopped",
                    send,
                    Command::Sweep,
                )
            }
            {key("Normalize", None, !s.normalize, send, Command::Normalize)}
            {key("Reset", None, s.disabled, send, Command::Reset)}
        }
        if let Some(error) = &s.error {
            span { role: "alert", "{error}" }
        }
        if s.retry {
            {key("Retry", None, false, send, Command::Retry)}
        }
        div { class: "receiver",
            {slot("plot")}
            fieldset { class: "receiver-bank", disabled: s.disabled,
                {display_options(s, send)}
                div { class: "bench-pair",
                    for tab in ["Stimulus", "Bands", "Markers", "Calibration", "Trace", "Limits"] {
                        {key(tab, Some(s.tab == tab), false, send, Command::Tab(tab))}
                    }
                }
                if s.tab == "Stimulus" {
                    if s.segmented {
                        small { "Segmented sweep. Edit ranges and points in Bands." }
                    } else {
                        {slot("span")}
                    }
                    div { class: "bench-pair",
                        {
                            choice(
                                "Spacing",
                                if s.logarithmic { "log" } else { "linear" },
                                &[("log", "Log"), ("linear", "Linear")],
                                false,
                                false,
                                move |v| send.call(Command::Log(v == "log")),
                            )
                        }
                        {
                            number(
                                "Points",
                                s.points.into(),
                                Some((2., 1601.)),
                                true,
                                s.segmented,
                                move |v| send.call(Command::Points(v)),
                            )
                        }
                    }
                    {slot("reference")}
                } else {
                    {slot("controls")}
                }
            }
        }
        div { class: "bench-fields", {slot("ports")} }
        small {
            "Use an unpowered passive circuit. Normalize divides the response by the current complex trace. Reset clears the sweep, markers and standards."
        }
    }
}
crate::instrument_view!(NetworkPanel, Snapshot, Command, render);
mod controls;

mod limits;
mod plot;
