use super::{compact, exact};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

crate::instrument_view!(NodalTableView, Snapshot, NodalCommand, render);

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Category {
    Node,
    Voltage,
    Current,
    Output,
}

const CATEGORIES: [Category; 4] = [
    Category::Node,
    Category::Voltage,
    Category::Current,
    Category::Output,
];

impl Category {
    const fn filter(self) -> &'static str {
        match self {
            Self::Node => "Nodal voltages",
            Self::Voltage => "Other voltages",
            Self::Current => "Currents",
            Self::Output => "Outputs",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Node => "Node",
            Self::Voltage => "Voltage",
            Self::Current => "Current",
            Self::Output => "Output",
        }
    }
}

#[derive(Deserialize)]
struct Row {
    name: String,
    category: Category,
    positive: String,
    negative: String,
    value: f64,
    unit: String,
    phase: Option<f64>,
}

#[derive(Deserialize)]
struct Table {
    rows: Vec<Row>,
    frequency: Option<f64>,
    basis: Option<String>,
}

#[derive(Deserialize)]
struct Snapshot {
    table: Table,
    matches: BTreeSet<usize>,
    miss: bool,
    locate: bool,
    saving: bool,
    file: String,
    error: String,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum NodalCommand {
    Save { categories: Vec<Category> },
    Locate { index: usize },
    Scroll,
    Clear,
}

fn row(index: usize, reading: &Row, view: &Snapshot, send: Callback<NodalCommand>) -> Element {
    let title = format!("{} {}", exact(reading.value), reading.unit);
    let value = compact(reading.value, 8);
    let phase_title = reading
        .phase
        .map_or_else(|| "Undefined phase".into(), |v| format!("{}°", exact(v)));
    rsx! {
        tr {
            key: "{index}",
            aria_current: view.matches.contains(&index).then_some("true"),
            th {
                scope: "row",
                if view.locate {
                    button {
                        class: "locate-reading",
                        title: "Locate on schematic",
                        onclick: move |_| send.call(NodalCommand::Locate { index }),
                        "{reading.name}"
                    }
                } else {
                    "{reading.name}"
                }
            }
            td { {reading.category.label()} }
            td { if reading.positive.is_empty() { "—" } else { "{reading.positive}" } }
            td { if reading.negative.is_empty() { "—" } else { "{reading.negative}" } }
            td {
                title,
                "{value} {reading.unit}"
            }
            if view.table.frequency.is_some() {
                td {
                    title: phase_title,
                    if let Some(phase) = reading.phase {
                        {compact(phase, 8)}
                        "°"
                    } else { "—" }
                }
            }
        }
    }
}

fn rows(
    title: &str,
    view: &Snapshot,
    visible: &[(usize, &Row)],
    send: Callback<NodalCommand>,
) -> Element {
    let ac = view.table.frequency.is_some();
    let basis = view.table.basis.as_deref().filter(|s| !s.is_empty());
    rsx! {
        div {
            class: "nodal-scroll",
            tabindex: "0",
            aria_label: "Result rows",
            table {
                aria_label: title,
                thead {
                    tr {
                        th { scope: "col", "Name" }
                        th { scope: "col", "Quantity" }
                        th {
                            scope: "col",
                            title: "Positive voltage node or current origin",
                            "From (+)"
                        }
                        th {
                            scope: "col",
                            title: "Negative voltage node or current destination",
                            "To (−)"
                        }
                        th {
                            scope: "col",
                            if ac { "RMS" } else { "Value" }
                        }
                        if ac {
                            th {
                                scope: "col",
                                "Phase"
                                if let Some(label) = basis { " ({label})" }
                            }
                        }
                    }
                }
                tbody {
                    for &(index, reading) in visible {
                        {row(index, reading, view, send)}
                    }
                }
            }
        }
    }
}

fn render(view: &Snapshot, send: Callback<NodalCommand>) -> Element {
    let mut enabled = use_signal(|| [true; 4]);
    let source = use_context::<Signal<Snapshot>>();
    use_effect(move || {
        let _filters = enabled.read();
        if !source.read().matches.is_empty() {
            send.call(NodalCommand::Scroll);
        }
    });
    let flags = *enabled.read();
    let visible: Vec<_> = view
        .table
        .rows
        .iter()
        .enumerate()
        .filter(|(_, row)| flags[row.category as usize])
        .collect();
    let total = view.table.rows.len();
    let count = visible.len();
    let title = if view.table.frequency.is_some() {
        "Table of AC results"
    } else {
        "Table of DC results"
    };
    let status = if !view.file.is_empty() {
        format!("Saved {}", view.file)
    } else if !view.matches.is_empty() && !visible.iter().any(|(i, _)| view.matches.contains(i)) {
        "Matching rows are hidden by filters.".into()
    } else if view.miss {
        "No result at this point.".into()
    } else {
        String::new()
    };
    rsx! {
        section {
            class: "run-results nodal-table",
            aria_label: title,
            div {
                class: "nodal-filters",
                strong {
                    if let Some(frequency) = view.table.frequency {
                        "AC · " {compact(frequency, 8)} " Hz"
                    } else { "DC" }
                }
                for (i, category) in CATEGORIES.into_iter().enumerate() {
                    label {
                        input {
                            r#type: "checkbox",
                            checked: flags[i],
                            disabled: view.saving,
                            onchange: move |event| {
                                enabled.write()[i] = event.checked();
                                send.call(NodalCommand::Clear);
                            },
                        }
                        {category.filter()}
                    }
                }
                span { "{count} / {total}" }
                button {
                    r#type: "button",
                    disabled: view.saving || count == 0,
                    title: "Save the visible rows as text",
                    onclick: move |_| {
                        let categories = CATEGORIES.into_iter().filter(|c| flags[*c as usize]).collect();
                        send.call(NodalCommand::Save { categories });
                    },
                    if view.saving { "Saving…" } else { "Save as text…" }
                }
            }
            if !view.error.is_empty() {
                div { role: "alert", "{view.error}" }
            } else if !status.is_empty() {
                div {
                    role: "status",
                    title: "{status}",
                    "{status}"
                }
            }
            if count == 0 {
                div { class: "result-no-data", "No rows in the selected categories." }
            } else {
                {rows(title, view, &visible, send)}
            }
        }
    }
}
