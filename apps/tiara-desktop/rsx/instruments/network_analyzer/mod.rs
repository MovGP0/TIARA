use super::controls::{commit_on_enter, input_element};
use super::controls::{key, slot};
use dioxus::prelude::*;
use serde::Deserialize;

mod commands;
mod controls;
mod geometry;
mod knobs;
mod limits;
mod model;
mod plot;

use commands::{Control, NetworkCommand, Patch};
use knobs::Knob;
use model::{Format, MemoryView, Panel, Settings};

#[derive(Deserialize)]
struct Snapshot {
    id: String,
    settings: Settings,
    panel: Option<Panel>,
    connected: bool,
    busy: bool,
    error: String,
    retry: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Stimulus,
    Bands,
    Markers,
    Calibration,
    Trace,
    Limits,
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

fn display_options(s: &Settings, send: Callback<NetworkCommand>) -> Element {
    let format = s.format;
    let fixture = s.fixture;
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
                    move |parameter| {
                        let format = if format == Format::Swr && !matches!(parameter.as_str(), "s11"|"s22") {
                            Format::Magnitude
                        } else {
                            format
                        };
                        send.call(NetworkCommand::Change(Patch::Parameter {
                            fixture: if parameter == "transfer" { Some(false) } else { fixture },
                            parameter,
                            format:format.name(),
                        }));
                    },
                )
            }
            {
                choice(
                    "Display",
                    s.format.name(),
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
                    move |v| send.call(NetworkCommand::Change(Patch::Format(v))),
                )
            }
        }
        if s.format == Format::Delay {
            {
                number(
                    "Aperture (points)",
                    s.aperture.unwrap_or(11).into(),
                    Some((2., 1601.)),
                    true,
                    false,
                    move |v| send.call(NetworkCommand::Change(Patch::Aperture(v))),
                )
            }
        }
    }
}
fn summary(snapshot: &Snapshot, panel: &Panel, send: Callback<NetworkCommand>) -> Element {
    let busy = snapshot.busy;
    let state = if !snapshot.connected || snapshot.panel.is_none() {
        "disconnected"
    } else if busy {
        "live"
    } else {
        "stopped"
    };
    let parameter = snapshot.settings.parameter.to_uppercase();
    let detail = panel.trace.as_ref().map_or_else(
        || parameter.clone(),
        |trace| format!("{parameter} · {} points", trace.points.len()),
    );
    let normalize = !busy
        && panel.trace.as_ref().is_some_and(|trace| !trace.calibrated)
        && panel
            .processing
            .as_ref()
            .is_none_or(|processing| processing.math == "off");
    rsx! {
        div {
            class: "bench-keys vi-summary",
            div {
                class: "vi-status",
                role: "status",
                "data-state": state,
                strong { "{state}" }
                span { "{detail}" }
            }
            {
                key(
                    if busy { "Sweeping" } else { "Sweep" },
                    None,
                    state != "stopped",
                    send,
                    NetworkCommand::Sweep,
                )
            }
            {key("Normalize", None, !normalize, send, NetworkCommand::Control(Control::Calibrate))}
            {key("Reset", None, snapshot.panel.is_none() || busy, send, NetworkCommand::Control(Control::Reset))}
        }
        if !snapshot.error.is_empty() {
            span { role: "alert", "{snapshot.error}" }
        }
        if snapshot.retry {
            {key("Retry", None, false, send, NetworkCommand::Retry)}
        }
    }
}

fn stimulus(snapshot: &Snapshot, send: Callback<NetworkCommand>) -> Element {
    let settings = &snapshot.settings;
    let segmented = !settings.segments.is_empty();
    rsx! {
        if segmented {
            small { "Segmented sweep. Edit ranges and points in Bands." }
        } else {
            {Knob::Start.render(&snapshot.id,settings,send)}
            {Knob::Stop.render(&snapshot.id,settings,send)}
        }
        div {
            class:"bench-pair",
            {
                choice(
                    "Spacing",
                    if settings.logarithmic { "log" } else { "linear" },
                    &[("log", "Log"), ("linear", "Linear")],
                    false,
                    false,
                    move |v| send.call(NetworkCommand::Change(Patch::Logarithmic(v == "log"))),
                )
            }
            {
                number(
                    "Points",
                    settings.points,
                    Some((2., 1601.)),
                    true,
                    segmented,
                    move |v| send.call(NetworkCommand::Change(Patch::Points(v))),
                )
            }
        }
        {Knob::Reference.render(&snapshot.id,settings,send)}
    }
}

fn render(snapshot: &Snapshot, send: Callback<NetworkCommand>) -> Element {
    let mut tab = use_signal(|| Tab::Stimulus);
    let select = use_callback(move |next| tab.set(next));
    let memory = use_signal(MemoryView::default);
    let settings = &snapshot.settings;
    let empty = Panel::default();
    let panel = snapshot.panel.as_ref().unwrap_or(&empty);
    let span = settings.bounds();
    let screen = plot::Snapshot::from(geometry::Input {
        settings,
        panel,
        start: span.start_hz,
        stop: span.stop_hz,
        memory_view: memory(),
    });
    rsx! {
        {summary(snapshot,panel,send)}
        div {
            class: "receiver",
            {plot::render(&screen)}
            fieldset {
                class: "receiver-bank",
                disabled: snapshot.panel.is_none() || snapshot.busy,
                {display_options(settings, send)}
                div {
                    class: "bench-pair",
                    for (id,label) in [
                        (Tab::Stimulus,"Stimulus"),
                        (Tab::Bands,"Bands"),
                        (Tab::Markers,"Markers"),
                        (Tab::Calibration,"Calibration"),
                        (Tab::Trace,"Trace"),
                        (Tab::Limits,"Limits"),
                    ] {
                        {key(label, Some(tab() == id), false, select, id)}
                    }
                }
                match tab() {
                    Tab::Stimulus => stimulus(snapshot,send),
                    Tab::Bands => rsx! { controls::Bands { apply: send } },
                    Tab::Markers => rsx! { controls::Markers { dispatch: send } },
                    Tab::Calibration => controls::calibration(settings,panel,send),
                    Tab::Trace => controls::trace(panel,memory,send),
                    Tab::Limits => {
                        // Only changing the committed table or display resets local edits.
                        let config=panel.limits.as_ref().map(|status|&status.config);
                        let revision=serde_json::to_string(&(settings.format.name(),config)).unwrap_or_default();
                        rsx! { limits::LimitTable { key:"{revision}", send } }
                    }
                }
            }
        }
        div { class: "bench-fields", {slot("ports")} }
        small {
            "Use an unpowered passive circuit. Normalize divides the response by the current complex trace. Reset clears the sweep, markers and standards."
        }
    }
}

crate::instrument_view!(NetworkPanel, Snapshot, NetworkCommand, render);
