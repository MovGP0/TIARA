use super::fields::{choice, list, number};
use crate::instruments::controls::{commit_on_enter, input_element, key, slot};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[derive(Default)]
struct Channel {
    label: String,
    unit: Option<String>,
    coupling: Option<String>,
    loaded: bool,
    probe_ratio: Option<f64>,
    bias: f64,
    skew_ns: f64,
    inverted: bool,
    bandwidth_limit: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    mode: String,
    depth: u32,
    averages: u32,
    frame_limit: u32,
    timeout_seconds: f64,
    interval_seconds: f64,
}
#[derive(Deserialize)]
struct Acquisition {
    channel: Channel,
    settings: Settings,
    selected: u32,
    disabled: bool,
    dt: f64,
    summary: Option<String>,
    depth: u32,
    averaged: u32,
}
#[derive(Clone, Serialize)]
enum AcquisitionCommand {
    Label(String),
    Unit(String),
    Coupling(String),
    Loaded(bool),
    Probe(f64),
    Bias(f64),
    Skew(f64),
    Invert(bool),
    Bandwidth(bool),
    Mode(String),
    Depth(String),
    Averages(String),
    Frames(f64),
    Timeout(f64),
    Interval(f64),
}
fn channel_inputs(v: &Channel, channel: u32, send: Callback<AcquisitionCommand>) -> Element {
    use AcquisitionCommand::{Bandwidth, Bias, Coupling, Invert, Label, Loaded, Probe, Skew, Unit};
    let unit = v.unit.as_deref().unwrap_or("V");
    rsx! {
        div { class: "scope-pair",
            label {
                "Channel label"
                for id in [format!("{channel}:{}", v.label)] {
                    input {
                        key: "{id}",
                        r#type: "text",
                        initial_value: v.label.as_str(),
                        maxlength: "32",
                        placeholder: "CH{channel}",
                        onkeydown: move |e| commit_on_enter(&e),
                        onblur: move |e| {
                            if let Some(field) = input_element(&e) && field.value() != field.default_value()
                            {
                                send.call(Label(field.value()));
                            }
                        },
                    }
                }
            }
            {list("Unit", unit, &["V", "A", "W", "U"], move |v| send.call(Unit(v)))}
            {
                choice(
                    "Coupling",
                    v.coupling.as_deref().unwrap_or("dc"),
                    [("dc", "DC"), ("ac", "AC · 10 Hz"), ("ground", "Ground")],
                    move |v| send.call(Coupling(v)),
                )
            }
            {
                choice(
                    "Input load",
                    if v.loaded { "loaded" } else { "ideal" },
                    [("ideal", "Ideal"), ("loaded", "1 MΩ")],
                    move |v| send.call(Loaded(v == "loaded")),
                )
            }
            {
                number(
                    "Probe ratio ×",
                    v.probe_ratio.unwrap_or(1.),
                    Some(1e-6),
                    Some(1e6),
                    false,
                    move |n| send.call(Probe(n)),
                )
            }
            {
                number(
                    &format!("Bias ({unit})"),
                    v.bias,
                    Some(-1e30),
                    Some(1e30),
                    false,
                    move |n| send.call(Bias(n)),
                )
            }
            {
                number(
                    "Deskew (ns)",
                    v.skew_ns,
                    Some(-100.),
                    Some(100.),
                    false,
                    move |n| send.call(Skew(n)),
                )
            }
            div { class: "scope-bits",
                label {
                    input {
                        r#type: "checkbox",
                        checked: v.inverted,
                        onchange: move |e| send.call(Invert(e.checked())),
                    }
                    " Invert"
                }
                label {
                    input {
                        r#type: "checkbox",
                        checked: v.bandwidth_limit,
                        onchange: move |e| send.call(Bandwidth(e.checked())),
                    }
                    " 20 MHz limit"
                }
            }
        }
    }
}
fn acquisition_settings(a: &Settings, send: Callback<AcquisitionCommand>) -> Element {
    use AcquisitionCommand::{Averages, Depth, Frames, Interval, Mode, Timeout};
    let mut depths = vec![0, 101, 501, 1001, 2001, 4097, 8193, 16385, 32768];
    if !depths.contains(&a.depth) {
        depths.push(a.depth);
    }
    rsx! {
        div { class: "scope-bank",
            div { class: "scope-pair",
                {
                    choice(
                        "Acquisition",
                        &a.mode,
                        [
                            ("normal", "Normal"),
                            ("peak", "Peak detect"),
                            ("average", "Average"),
                            ("segments", "Segments"),
                            ("roll", "Roll"),
                        ],
                        move |v| send.call(Mode(v)),
                    )
                }
                {
                    choice(
                        "Record depth",
                        &a.depth.to_string(),
                        depths
                            .into_iter()
                            .map(|n| (n, if n == 0 { "Auto".to_owned() } else { n.to_string() })),
                        move |v| send.call(Depth(v)),
                    )
                }
                if a.mode == "average" {
                    {
                        choice(
                            "Averages",
                            &a.averages.to_string(),
                            (1..=16).map(|i| (1 << i, (1 << i).to_string())),
                            move |v| send.call(Averages(v)),
                        )
                    }
                }
                {
                    number(
                        "Frame count",
                        a.frame_limit.into(),
                        Some(1.),
                        Some(1024.),
                        true,
                        move |n| send.call(Frames(n)),
                    )
                }
                if a.mode == "segments" {
                    {
                        number(
                            "Timeout (s)",
                            a.timeout_seconds,
                            Some(0.),
                            Some(9000.),
                            false,
                            move |n| send.call(Timeout(n)),
                        )
                    }
                } else {
                    {
                        number(
                            "Interval (s)",
                            a.interval_seconds,
                            Some(0.),
                            Some(9000.),
                            false,
                            move |n| send.call(Interval(n)),
                        )
                    }
                }
            }
        }
    }
}
fn render(s: &Acquisition, send: Callback<AcquisitionCommand>) -> Element {
    let v = &s.channel;
    let a = &s.settings;
    let channel = s.selected + 1;
    rsx! {
        div { class: "scope-acquisition",
            fieldset { disabled: s.disabled,
                legend { "CH{channel} input" }
                {channel_inputs(v, channel, send)}
                if v.loaded {
                    small { "Waveform solver only. The shunt stays connected while stopped or hidden." }
                }
                if v.bandwidth_limit && s.dt >= 25e-9 {
                    small { role: "alert",
                        "Source rate ≤40 MSa/s. This record cannot resolve the 20 MHz cutoff."
                    }
                }
                details {
                    summary { "Input conversion" }
                    "AC blocks DC at 10 Hz. Both filters use one-pole exponential responses. Ground reads zero without shorting the input. The signed probe gain is applied before bias. Positive skew advances a delayed probe using linear interpolation. Only overlapping samples are kept."
                }
                {acquisition_settings(a, send)}
            }
            if let Some(summary) = &s.summary {
                output { "{summary}" }
                if a.mode != "roll" && s.depth < a.depth {
                    small { "Fewer samples available on the shared simulation clock." }
                }
            }
            if a.mode == "average" {
                small { "{s.averaged}/{a.averages} trigger-aligned sweeps" }
            }
            if a.mode == "peak" {
                small {
                    "Extrema include available samples only. Events faster than the source clock may go undetected."
                }
            }
            if a.mode == "roll" {
                small {
                    "Roll scrolls by simulation time. Triggering, XY, zoom and segments are unavailable."
                }
            }
            if a.mode == "segments" {
                small {
                    "Run collects one segment per trigger. Single and free running are unavailable. A zero timeout waits indefinitely."
                }
            }
            {slot("playback")}
        }
    }
}
crate::instrument_view!(ScopeAcquisition, Acquisition, AcquisitionCommand, render);

#[derive(Deserialize)]
struct Playback {
    recording: bool,
    segments: bool,
    current: Option<u32>,
    count: u32,
    start: u32,
    end: i32,
    summary: String,
    capacity: u32,
    frame: String,
    repeat: bool,
}
#[derive(Serialize, Clone)]
enum PlaybackCommand {
    Stop,
    Record,
    Clear,
    From(f64),
    To(f64),
    Seek(String),
    First,
    Reverse,
    Pause,
    Forward,
    Loop,
    Exit,
}
fn playback(s: &Playback, send: Callback<PlaybackCommand>) -> Element {
    use PlaybackCommand::{
        Clear, Exit, First, Forward, From, Loop, Pause, Record, Reverse, Seek, Stop, To,
    };
    let available = !s.recording && s.count > 0;
    rsx! {
        div { class: "scope-bank",
            div { class: "scope-row",
                if s.recording {
                    {key("Stop recording", None, false, send, Stop)}
                } else if !s.segments {
                    {key("Record frames", None, s.current.is_some(), send, Record)}
                }
                if available {
                    {key("Clear frames", None, false, send, Clear)}
                }
            }
            output { "{s.summary}" }
            small { "32 MiB per device · up to {s.capacity} frames at this depth" }
            if available {
                div { class: "scope-pair",
                    {
                        number(
                            "First frame",
                            (s.start + 1).into(),
                            Some(1.),
                            Some((s.end + 1).into()),
                            true,
                            move |v| send.call(From(v)),
                        )
                    }
                    {
                        number(
                            "Last frame",
                            (s.end + 1).into(),
                            Some((s.start + 1).into()),
                            Some(s.count.into()),
                            true,
                            move |v| send.call(To(v)),
                        )
                    }
                }
                label {
                    "Frame {s.frame}"
                    input {
                        r#type: "range",
                        min: "{s.start}",
                        max: "{s.end}",
                        value: s.current.unwrap_or(s.start).to_string(),
                        oninput: move |e| send.call(Seek(e.value())),
                    }
                }
                div { class: "scope-row",
                    {key("First", None, false, send, First)}
                    {key("Reverse", None, false, send, Reverse)}
                    {key("Pause", None, false, send, Pause)}
                    {key("Forward", None, false, send, Forward)}
                    {key("Loop", Some(s.repeat), false, send, Loop)}
                    {key("Exit replay", None, s.current.is_none(), send, Exit)}
                }
                {slot("segments")}
            }
        }
    }
}
crate::instrument_view!(ScopePlayback, Playback, PlaybackCommand, playback);

#[derive(Deserialize)]
struct Segments {
    layout: String,
    first: usize,
    channel: usize,
    lines: Vec<Line>,
}
#[derive(Deserialize)]
struct Line {
    points: String,
    stroke: String,
}
#[derive(Serialize, Clone)]
enum SegmentCommand {
    Layout(String),
    Seek(usize),
}
fn segments(s: &Segments, send: Callback<SegmentCommand>) -> Element {
    let first = s.first;
    let last = first + s.lines.len();
    rsx! {
        {
            list(
                "Segment view",
                &s.layout,
                &["Adjacent", "Overlay", "Waterfall", "Perspective", "Mosaic"],
                move |v| send.call(SegmentCommand::Layout(v)),
            )
        }
        svg {
            view_box: "0 0 256 146",
            role: "img",
            "aria-label": "{s.layout} segment overview",
            for (i, line) in s.lines.iter().enumerate() {
                polyline {
                    points: line.points.as_str(),
                    stroke: line.stroke.as_str(),
                    fill: "none",
                    onclick: move |_| send.call(SegmentCommand::Seek(first + i)),
                }
            }
        }
        small { "CH{s.channel+1} · segments {first+1}–{last}" }
    }
}
crate::instrument_view!(ScopeSegments, Segments, SegmentCommand, segments);
