use super::{FileCommand, key};
use crate::instruments::{
    rf_math::{Pulse, pulses, rf_dwell_ps},
    units::editable,
};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::fmt::Write;

const PAGE: usize = 5;

#[derive(Default, Deserialize, Serialize)]
struct Train {
    enabled: bool,
    rows: Vec<Pulse>,
}

#[derive(Deserialize)]
struct Snapshot {
    #[serde(default)]
    train: Train,
    disabled: bool,
}

#[derive(Clone)]
enum TrainCommand {
    File(FileCommand),
    Train(bool),
    View,
    Previous,
    Next,
}

crate::instrument_view!(RfTrain, Snapshot, Train, render);

fn dwell_ticks(row: &Pulse) -> f64 {
    rf_dwell_ps(row.on_seconds, row.off_seconds, f64::from(row.repeat))
}

fn preview(rows: &[Pulse]) -> Element {
    let mut path = String::from("M0 39");
    let mut ticks = 0.0;
    let mut count = 0;
    let pulses: u64 = rows.iter().map(|row| u64::from(row.repeat)).sum();
    let seconds = rows.iter().map(dwell_ticks).sum::<f64>() / 1e12;
    let duration = editable(seconds, "s");
    for row in rows.iter().take(96) {
        let on = (row.on_seconds * 1e12).round();
        let off = (row.off_seconds * 1e12).round();
        let repeat = row.repeat;
        for _ in 0..repeat.min(96 - count) {
            ticks += on;
            let _ = write!(path, " V5 H{ticks}");
            ticks += off;
            let _ = write!(path, " V39 H{ticks}");
            count += 1;
        }
    }
    let unit = if pulses == 1 { "pulse" } else { "pulses" };
    rsx! {
        div { class: "rf-train-preview",
            div {
                b { "{pulses} {unit} · {duration} per train" }
                span { if u64::from(count) < pulses { "First {count} pulses" } else { "One cycle" } }
            }
            svg { role: "img", "aria-label": "Pulse train timing", view_box: "0 0 {ticks} 44", preserve_aspect_ratio: "none",
                path { d: path, stroke: "currentColor", fill: "none", stroke_width: "2", vector_effect: "non-scaling-stroke" }
            }
        }
    }
}

fn render(v: &Snapshot, change: Callback<Train>) -> Element {
    let snapshot = use_context::<Signal<Snapshot>>();
    let disabled = v.disabled;
    let enabled = v.train.enabled;
    let rows = &v.train.rows;
    let mut viewing = use_signal(move || enabled);
    let mut page = use_signal(|| 0usize);
    let mut loading = use_signal(|| false);
    let mut error = use_signal(String::new);
    let send = use_callback(move |command: TrainCommand| match command {
        TrainCommand::View => viewing.set(!viewing()),
        TrainCommand::Previous => page.set(page().saturating_sub(1)),
        TrainCommand::Next => page.set(page() + 1),
        TrainCommand::Train(enabled) => {
            let rows = snapshot.read().train.rows.clone();
            change.call(Train { enabled, rows });
        }
        TrainCommand::File(file) => {
            loading.set(matches!(file, FileCommand::Reading));
            match file {
                FileCommand::Failed(reason) => error.set(reason),
                FileCommand::Loaded(text) if !snapshot.read().disabled => match pulses(&text) {
                    Ok(rows) => {
                        error.set(String::new());
                        page.set(0);
                        viewing.set(true);
                        change.call(Train {
                            enabled: true,
                            rows,
                        });
                    }
                    Err(reason) => error.set(reason),
                },
                _ => {}
            }
        }
    });
    let mode = if enabled { "train" } else { "single" };
    let empty = rows.is_empty();
    let blocked = disabled || loading();
    let shown = viewing();
    let offset = page().min(rows.len().saturating_sub(1) / PAGE) * PAGE;
    let end = (offset + PAGE).min(rows.len());
    let problem = error();
    rsx! {
        div { class: "bench-keys",
            label { "Pulse mode"
                select { value: mode, disabled: blocked, onchange: move |event| send.call(TrainCommand::Train(event.value() == "train")),
                    option { value: "single", selected: !enabled, "Single" }
                    option { value: "train", selected: enabled, disabled: empty, "Train" }
                }
            }
            {super::file_picker("train",blocked,send,TrainCommand::File)}
            {key("View train", disabled || empty, Some(shown && !empty), send, TrainCommand::View)}
        }
        if !problem.is_empty() { span { role: "alert", "{problem}" } }
        if !disabled && empty {
            small { "Load a CSV to select Train. Use on time, off time and optional repeat count. Bare times are in µs." }
        }
        if shown && !empty {
            {preview(rows)}
            table { aria_label: "Pulse train list", class: "rf-train-table",
                thead { tr { th { "SN" } th { "On time" } th { "Off time" } th { "Repeat" } th { "Dwell time" } } }
                tbody {
                    for (i,row) in rows.iter().skip(offset).take(PAGE).enumerate() {
                        tr { td { "{offset + i + 1}" } td { {editable(row.on_seconds,"s")} } td { {editable(row.off_seconds,"s")} } td { "{row.repeat}" } td { {editable(dwell_ticks(row)/1e12,"s")} } }
                    }
                }
            }
            if rows.len() > PAGE {
                div { class: "bench-keys",
                    {key("Previous sets", offset == 0, None, send, TrainCommand::Previous)}
                    span { "{offset + 1}–{end} / {rows.len()}" }
                    {key("Next sets", end == rows.len(), None, send, TrainCommand::Next)}
                }
            }
        }
    }
}
