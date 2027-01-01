mod ac;
mod digital;
mod find;
mod nodal;
mod noise;
mod periodic;
mod sweep;

use crate::instruments::units::reading;
use dioxus::prelude::*;
use js_sys::Number;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Serialize)]
enum Mode {
    Curves,
    Table,
}

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "The adapter uses explicit command tags"
)]
enum ResultsCommand {
    CloseCommand,
    FocusCommand,
    PlotCommand {
        run: Value,
        key: String,
        axes: Option<Axes>,
    },
    ModeCommand {
        mode: Mode,
    },
    DigitalCommand {
        end: Option<String>,
        ideal: bool,
    },
    PeriodicCommand,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Axes {
    x_label: String,
    y_label: String,
}

#[derive(Deserialize)]
struct Dialog<T> {
    id: String,
    data: T,
}

type SendResults = Callback<ResultsCommand>;

fn number(value: f64) -> String {
    Number::from(value)
        .to_string_with_radix(10)
        .map_or_else(|_| value.to_string(), String::from)
}

fn precision(value: f64, digits: u8) -> f64 {
    Number::from(value)
        .to_precision(digits)
        .ok()
        .and_then(|text| String::from(text).parse().ok())
        .unwrap_or(value)
}

fn engineering(value: f64, unit: &str) -> String {
    if value != 0.0 && !(1e-12..9.999_99e14).contains(&value.abs()) {
        let rounded = precision(value, 6);
        if !(1e-12..1e15).contains(&rounded.abs()) {
            return format!("{rounded:e} {unit}");
        }
    }
    reading(value, unit)
}

fn count(value: usize, noun: &str) -> String {
    let suffix = if value == 1 { "" } else { "s" };
    format!("{value} {noun}{suffix}")
}

fn range(rows: &[Vec<f64>], unit: &str) -> String {
    let mut summary = count(rows.len(), "sample");
    if let Some(first) = rows.first().and_then(|r| r.first()) {
        summary.push_str(" · ");
        summary.push_str(&engineering(*first, unit));
    }
    if rows.len() > 1
        && let Some(last) = rows.last().and_then(|r| r.first())
    {
        summary.push_str(" – ");
        summary.push_str(&engineering(*last, unit));
    }
    summary
}

fn heading(id: &str, title: &str, close: &str, busy: bool, send: SendResults) -> Element {
    rsx! {
        header {
            onmounted: move |_| send.call(ResultsCommand::FocusCommand),
            h2 {
                id,
                "{title}"
            }
            button {
                r#type: "button",
                disabled: busy,
                aria_label: "Close {close}",
                onclick: move |_| send.call(ResultsCommand::CloseCommand),
                "×"
            }
        }
    }
}

fn close_button(send: SendResults) -> Element {
    rsx! {
        button {
            r#type: "button",
            class: "primary",
            onclick: move |_| send.call(ResultsCommand::CloseCommand),
            "Close"
        }
    }
}

fn modes(mut selected: Signal<Mode>, disabled: bool, notify: Option<SendResults>) -> Element {
    rsx! {
        for (mode, label) in [(Mode::Curves, "Curves"), (Mode::Table, "Table")] {
            button {
                r#type: "button",
                disabled: mode == Mode::Curves && disabled,
                aria_pressed: (selected() == mode).to_string(),
                onclick: move |_| {
                    selected.set(mode);
                    if let Some(send) = notify {
                        send.call(ResultsCommand::ModeCommand { mode });
                    }
                },
                "{label}"
            }
        }
    }
}

const PAGE: usize = 100;
fn pages(mut offset: Signal<usize>, size: usize, total: usize, suffix: &str) -> Element {
    let start = offset();
    let first = start + 1;
    let last = (start + size).min(total);
    rsx! {
        if total > size {
            button {
                r#type: "button",
                disabled: start == 0,
                onclick: move |_| offset.set(start.saturating_sub(size)),
                "Previous{suffix}"
            }
            span { "{first}–{last} of {total}" }
            button {
                r#type: "button",
                disabled: last >= total,
                onclick: move |_| offset.set(last),
                "Next{suffix}"
            }
        }
    }
}

fn quantity(labels: &[String], mut column: Signal<usize>) -> Element {
    rsx! {
        label {
            "Quantity "
            select {
                onchange: move |event| {
                    if let Ok(index) = event.value().parse() {
                        column.set(index);
                    }
                },
                for (index, label) in labels.iter().enumerate().skip(1) {
                    option {
                        value: "{index}",
                        selected: column() == index,
                        "{label}"
                    }
                }
            }
        }
    }
}
