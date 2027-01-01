use super::key;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

#[derive(Deserialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The snapshot reports independent switch and terminal states."
)]
struct Snapshot {
    enabled: bool,
    disabled: bool,
    blocked: bool,
    problem: String,
    offset: usize,
    count: usize,
    shown: bool,
    rows: Vec<(String, String, u32, String)>,
    duration: String,
    pulses: u64,
    preview: Vec<(u64, u64, u32)>,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum Command {
    File(super::FileCommand),
    Train(bool),
    View,
    Previous,
    Next,
}

crate::instrument_view!(RfTrain, Snapshot, Command, render);

fn preview(v: &Snapshot) -> Element {
    let mut path = String::from("M0 39");
    let mut ticks = 0;
    let mut count = 0;
    for &(on, off, repeat) in &v.preview {
        for _ in 0..repeat.min(96 - count) {
            ticks += on;
            let _ = write!(path, " V5 H{ticks}");
            ticks += off;
            let _ = write!(path, " V39 H{ticks}");
            count += 1;
        }
    }
    let pulses = if v.pulses == 1 { "pulse" } else { "pulses" };
    rsx! {
        div { class: "rf-train-preview",
            div {
                b { "{v.pulses} {pulses} · {v.duration} per train" }
                span { if u64::from(count) < v.pulses { "First {count} pulses" } else { "One cycle" } }
            }
            svg { role: "img", "aria-label": "Pulse train timing", view_box: "0 0 {ticks} 44", preserve_aspect_ratio: "none",
                path { d: path, stroke: "currentColor", fill: "none", stroke_width: "2", vector_effect: "non-scaling-stroke" }
            }
        }
    }
}

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    let mode = if v.enabled { "train" } else { "single" };
    let end = v.offset + v.rows.len();
    let empty = v.count == 0;
    rsx! {
        div { class: "bench-keys",
            label { "Pulse mode"
                select { value: mode, disabled: v.blocked, onchange: move |event| send.call(Command::Train(event.value() == "train")),
                    option { value: "single", selected: !v.enabled, "Single" }
                    option { value: "train", selected: v.enabled, disabled: empty, "Train" }
                }
            }
            {super::file_picker("train",v.blocked,send,Command::File)}
            {key("View train", v.disabled || empty, Some(v.shown && !empty), send, Command::View)}
        }
        if !v.problem.is_empty() { span { role: "alert", "{v.problem}" } }
        if !v.disabled && empty {
            small { "Load a CSV to select Train. Use on time, off time and optional repeat count. Bare times are in µs." }
        }
        if v.shown && !empty {
            {preview(v)}
            table { aria_label: "Pulse train list", class: "rf-train-table",
                thead { tr { th { "SN" } th { "On time" } th { "Off time" } th { "Repeat" } th { "Dwell time" } } }
                tbody {
                    for (i,(on, off, repeat, dwell)) in v.rows.iter().enumerate() {
                        tr { td { "{v.offset + i + 1}" } td { "{on}" } td { "{off}" } td { "{repeat}" } td { "{dwell}" } }
                    }
                }
            }
            if v.count > 5 {
                div { class: "bench-keys",
                    {key("Previous sets", v.offset == 0, None, send, Command::Previous)}
                    span { "{v.offset + 1}–{end} / {v.count}" }
                    {key("Next sets", end == v.count, None, send, Command::Next)}
                }
            }
        }
    }
}
