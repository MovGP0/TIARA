use super::focus;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ConverterBrowser, Snapshot, ConverterCommand, render);

const TOPOLOGIES: [(&str, &str); 4] = [
    ("buck", "Buck"),
    ("boost", "Boost"),
    ("buckBoost", "Buck-Boost"),
    ("inverting", "Inverting"),
];
const FIELDS: [&str; 6] = [
    "Min Input Voltage",
    "Max Input Voltage",
    "Output Voltage",
    "Max Output Current",
    "Min Frequency",
    "Max Frequency",
];

#[derive(Deserialize)]
struct Snapshot {
    id: String,
    info: Catalogue,
    busy: bool,
    sequence: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Catalogue {
    manufacturers: Vec<String>,
    filters: Filters,
    rows: Vec<Row>,
    selected_row: Option<usize>,
    missing_example: Option<String>,
    status: String,
    error: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Filters {
    topology: String,
    manufacturer: String,
    values: [String; 6],
    automotive: bool,
    pmbus: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Row {
    manufacturer: String,
    name: String,
    topology: String,
    input_voltage: String,
    output_voltage: String,
    output_current: String,
    frequency: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum ConverterCommand {
    Edit(Filters),
    Select(usize),
}

type SendCommand = Callback<ConverterCommand>;

fn edit(mut draft: Signal<Filters>, send: SendCommand, update: impl FnOnce(&mut Filters)) {
    update(&mut draft.write());
    send.call(ConverterCommand::Edit(draft()));
}

fn render(view: &Snapshot, send: SendCommand) -> Element {
    let info = &view.info;
    let snapshot = use_context::<Signal<Snapshot>>();
    let mut draft = use_signal(|| info.filters.clone());
    // Reconcile only an acknowledged native reply, never a busy or error refresh.
    use_effect(use_reactive((&view.sequence,), move |(sequence,)| {
        if sequence > 0 {
            draft.set(snapshot.peek().info.filters.clone());
        }
    }));
    let locked = view.busy || info.missing_example.is_some();
    rsx! {
        {filters(view, draft, send)}
        if let Some(example) = &info.missing_example {
            p {
                class: "converter-question",
                role: "status",
                "Example “{example}” is missing. Open the converter add-on download in your browser? The add-on is not installed automatically."
            }
        }
        div {
            class: "converter-results",
            table {
                aria_label: "Converters",
                thead {
                    tr {
                        for heading in ["Manufacturer", "Name", "Topology", "Vin", "Vout", "Iout", "Frequency"] {
                            th { scope: "col", "{heading}" }
                        }
                    }
                }
                tbody {
                    for (index, row) in info.rows.iter().enumerate() {
                        {result(row, index, info.selected_row == Some(index), locked, send)}
                    }
                }
            }
        }
        p {
            class: "dialog-hint",
            role: "status",
            "{info.status}"
            if info.rows.is_empty() && info.error.as_ref().is_none_or(String::is_empty) {
                " — No matching converters."
            }
        }
    }
}

fn filters(view: &Snapshot, draft: Signal<Filters>, send: SendCommand) -> Element {
    let current = draft.read();
    rsx! {
        fieldset {
            class: "converter-filters",
            disabled: view.info.missing_example.is_some(),
            label {
                class: "dialog-field",
                "Manufacturer"
                select {
                    value: "{current.manufacturer}",
                    onmounted: focus,
                    onchange: move |e| edit(draft, send, |f| f.manufacturer = e.value()),
                    for name in &view.info.manufacturers {
                        option {
                            value: "{name}",
                            selected: current.manufacturer == *name,
                            "{name}"
                        }
                    }
                }
            }
            label {
                class: "dialog-field",
                "Topology"
                select {
                    value: "{current.topology}",
                    onchange: move |e| edit(draft, send, |f| f.topology = e.value()),
                    for (kind, caption) in TOPOLOGIES {
                        option {
                            value: kind,
                            selected: current.topology == kind,
                            "{caption}"
                        }
                    }
                }
            }
            for (i, caption) in FIELDS.iter().enumerate() {
                label {
                    class: "dialog-field",
                    r#for: "{view.id}-{i}",
                    "{caption}"
                    input {
                        id: "{view.id}-{i}",
                        value: "{current.values[i]}",
                        oninput: move |e| edit(draft, send, |f| f.values[i] = e.value()),
                    }
                }
            }
            label {
                input {
                    r#type: "checkbox",
                    checked: current.automotive,
                    onchange: move |e| edit(draft, send, |f| f.automotive = e.checked()),
                }
                "Automotive"
            }
            label {
                input {
                    r#type: "checkbox",
                    checked: current.pmbus,
                    onchange: move |e| edit(draft, send, |f| f.pmbus = e.checked()),
                }
                "PMBus"
            }
        }
    }
}

fn result(row: &Row, index: usize, selected: bool, locked: bool, send: SendCommand) -> Element {
    let topology = TOPOLOGIES
        .iter()
        .find(|(kind, _)| *kind == row.topology)
        .map_or(row.topology.as_str(), |(_, label)| *label);
    rsx! {
        tr {
            key: "{row.manufacturer}-{row.name}-{index}",
            class: selected.then_some("selected"),
            td { "{row.manufacturer}" }
            td {
                button {
                    r#type: "button",
                    aria_pressed: "{selected}",
                    disabled: locked,
                    onclick: move |_| send.call(ConverterCommand::Select(index)),
                    "{row.name}"
                }
            }
            td { "{topology}" }
            td { "{row.input_voltage}" }
            td { "{row.output_voltage}" }
            td { "{row.output_current}" }
            td { "{row.frequency}" }
        }
    }
}
