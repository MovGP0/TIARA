use super::{choice, key};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    axis: String,
    kind: String,
    start_hz: String,
    stop_hz: String,
    start: String,
    stop: String,
    unit: String,
    active: bool,
    valid: bool,
}

#[derive(Deserialize)]
struct Snapshot {
    rows: Vec<Row>,
    axes: Vec<(String, String)>,
    enabled: bool,
    visible: bool,
    dirty: bool,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Command {
    Enable {
        value: bool,
    },
    Visible {
        value: bool,
    },
    Remove {
        index: usize,
    },
    Edit {
        index: usize,
        field: Field,
        value: String,
    },
    Add,
    Apply,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
enum Field {
    Axis,
    Kind,
    StartHz,
    StopHz,
    Start,
    Stop,
}

crate::instrument_view!(NetworkLimits, Snapshot, Command, render);

fn render(v: &Snapshot, send: Callback<Command>) -> Element {
    if v.axes.is_empty() {
        return rsx! {
            small { "Limit testing is off. Select a rectangular display to edit limits." }
        };
    }
    let active = v.rows.iter().any(|r| r.kind != "off" && r.active);
    let axes = v
        .axes
        .iter()
        .map(|(id, label)| (id.as_str(), label.as_str()))
        .collect::<Vec<_>>();
    rsx! {
        div { class: "bench-pair",
            label {
                input {
                    r#type: "checkbox",
                    checked: v.enabled,
                    disabled: v.dirty || (!active && !v.enabled),
                    onchange: move |event| {
                        send
                            .call(Command::Enable {
                                value: event.checked(),
                            });
                    },
                }
                "Limit test"
            }
            label {
                input {
                    r#type: "checkbox",
                    checked: v.visible,
                    disabled: v.dirty || (!active && !v.visible),
                    onchange: move |event| {
                        send
                            .call(Command::Visible {
                                value: event.checked(),
                            });
                    },
                }
                "Show lines"
            }
        }
        div { class: "network-rows network-limit-rows",
            for (i, row) in v.rows.iter().enumerate() {
                {editor(i, row, &axes, send)}
            }
        }
        div { class: "bench-pair",
            {key("Add limit", None, v.rows.len() >= 64, send, Command::Add)}
            {
                key(
                    "Apply limits",
                    None,
                    !v.dirty || v.rows.iter().any(|r| !r.valid),
                    send,
                    Command::Apply,
                )
            }
        }
        small {
            if v.dirty {
                "Apply edits to update the test."
            } else if !active {
                "Add an upper or lower limit for this display."
            } else {
                "Upper and lower bounds include both endpoints. Red dots mark failed samples."
            }
        }
    }
}

fn editor(index: usize, r: &Row, axes: &[(&str, &str)], send: Callback<Command>) -> Element {
    let edit = move |field, value| {
        send.call(Command::Edit {
            index,
            field,
            value,
        });
    };
    let field = |name: &str, unit: &str, id: Field, value: &str| {
        rsx! {
            label {
                "{name}"
                if !unit.is_empty() {
                    " {unit}"
                }
                input {
                    r#type: "text",
                    value,
                    oninput: move |event| edit(id, event.value()),
                }
            }
        }
    };
    rsx! {
        div { role: "group", aria_label: "Limit {index+1}",
            div { class: "receiver-row",
                b {
                    "Limit {index+1}"
                    if !r.active {
                        " · Inactive"
                    }
                }
                {key("Remove", None, false, send, Command::Remove { index })}
            }
            div { class: "bench-pair",
                {choice("Response", &r.axis, axes, false, false, move |v| edit(Field::Axis, v))}
                {
                    choice(
                        "Bound",
                        &r.kind,
                        &[("upper", "Upper"), ("lower", "Lower"), ("off", "Off")],
                        false,
                        false,
                        move |v| edit(Field::Kind, v),
                    )
                }
                {field("Start", "Hz", Field::StartHz, &r.start_hz)}
                {field("Stop", "Hz", Field::StopHz, &r.stop_hz)}
                {field("Start", &r.unit, Field::Start, &r.start)}
                {field("Stop", &r.unit, Field::Stop, &r.stop)}
            }
            if !r.valid {
                small { role: "alert",
                    "Use increasing frequencies up to 4.5 GHz and finite limits."
                    if r.axis == "phase" {
                        " Phase range is ±180°."
                    }
                    if r.axis == "swr" {
                        " SWR must be at least one."
                    }
                }
            }
        }
    }
}
