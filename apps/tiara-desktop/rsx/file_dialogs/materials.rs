use super::focus;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(MaterialsReportView, Snapshot, MaterialsCommand, render);

const FIELDS: [(&str, &str); 7] = [
    ("label", "Label"),
    ("value", "Value"),
    ("footprint", "Footprint"),
    ("parameter1", "Parameter 1"),
    ("parameter2", "Parameter 2"),
    ("parameter3", "Parameter 3"),
    ("parameter4", "Parameter 4"),
];

#[derive(Deserialize)]
struct Snapshot {
    title: String,
    report: Report,
    busy: bool,
    error: String,
    status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Report {
    revision: String,
    source_name: String,
    bom_headings: Option<Vec<String>>,
    settings: Settings,
    grid: Grid,
    can_export: bool,
    #[serde(default)]
    help_available: bool,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Grid {
    headers: Vec<String>,
    rows: Vec<Vec<String>>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    single_component_per_line: bool,
    eliminate_extra_commas: bool,
    included_fields: Vec<bool>,
    order_by: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum MaterialsCommand {
    Close,
    Create(Settings),
    Print,
    Save,
    Help,
}

fn render(view: &Snapshot, send: Callback<MaterialsCommand>) -> Element {
    let report = &view.report;
    let settings = use_signal(|| report.settings.clone());
    let error = if view.error.is_empty() {
        report.error.as_deref().unwrap_or_default()
    } else {
        &view.error
    };
    rsx! {
        header {
            h2 { id: "{view.title}", "Bill of Materials" }
            button {
                r#type: "button",
                disabled: view.busy,
                aria_label: "Close Bill of Materials",
                onclick: move |_| send.call(MaterialsCommand::Close),
                "×"
            }
        }
        p { class: "bom-source", "{report.source_name}" }
        div {
            class: "bom-layout",
            {controls(settings, report.bom_headings.as_deref().unwrap_or_default(), view.busy)}
            {table_view(report)}
        }
        if !error.is_empty() {
            p {
                class: "dialog-error bom-message",
                role: "alert",
                "{error}"
            }
        }
        if !view.status.is_empty() {
            p {
                class: "bom-message",
                role: "status",
                "{view.status}"
            }
        }
        footer {
            class: "bom-actions",
            button {
                "data-materials-create": "true",
                r#type: "button",
                class: "primary",
                disabled: view.busy,
                onmounted: focus,
                onclick: move |_| send.call(MaterialsCommand::Create(settings())),
                "Create"
            }
            button {
                r#type: "button",
                disabled: view.busy || !report.can_export,
                onclick: move |_| send.call(MaterialsCommand::Print),
                "Print..."
            }
            button {
                r#type: "button",
                disabled: view.busy || !report.can_export,
                onclick: move |_| send.call(MaterialsCommand::Save),
                "Save..."
            }
            span { class: "toolbar-spacer" }
            button {
                r#type: "button",
                disabled: view.busy || !report.help_available,
                onclick: move |_| send.call(MaterialsCommand::Help),
                "Help"
            }
            button {
                r#type: "button",
                disabled: view.busy,
                onclick: move |_| send.call(MaterialsCommand::Close),
                "Close"
            }
        }
    }
}

fn controls(mut settings: Signal<Settings>, headings: &[String], busy: bool) -> Element {
    let captions = FIELDS
        .iter()
        .enumerate()
        .map(|(i, (_, fallback))| {
            i.checked_sub(3)
                .and_then(|j| headings.get(j))
                .filter(|s| !s.trim().is_empty())
                .map_or(*fallback, String::as_str)
        })
        .collect::<Vec<_>>();
    let draft = settings.read();
    rsx! {
        fieldset {
            disabled: busy,
            class: "bom-settings",
            legend { "Report settings" }
            label {
                input {
                    r#type: "checkbox",
                    checked: draft.single_component_per_line,
                    onchange: move |e| settings.write().single_component_per_line = e.checked(),
                }
                "Single component per line"
            }
            label {
                input {
                    r#type: "checkbox",
                    checked: draft.eliminate_extra_commas,
                    onchange: move |e| settings.write().eliminate_extra_commas = e.checked(),
                }
                "Eliminate extra commas"
            }
            fieldset {
                legend { "Include in Report" }
                for (i, caption) in captions.iter().enumerate() {
                    label {
                        input {
                            r#type: "checkbox",
                            checked: draft.included_fields.get(i).copied().unwrap_or_default(),
                            onchange: move |e| {
                                let mut value = settings.write();
                                value.included_fields.resize(FIELDS.len(), false);
                                value.included_fields[i] = e.checked();
                            },
                        }
                        "{caption}"
                    }
                }
            }
            label {
                "Group and Order By"
                select {
                    value: "{draft.order_by}",
                    onchange: move |e| settings.write().order_by = e.value(),
                    for (i, (field, _)) in FIELDS.iter().enumerate() {
                        option {
                            value: "{field}",
                            selected: draft.order_by == *field,
                            "{captions[i]}"
                        }
                    }
                }
            }
        }
    }
}

fn table_view(report: &Report) -> Element {
    let grid = &report.grid;
    rsx! {
        section {
            class: "bom-report",
            aria_label: "Generated Bill of Materials",
            table {
                thead {
                    tr {
                        for heading in &grid.headers {
                            th { scope: "col", "{heading}" }
                        }
                    }
                }
                tbody {
                    if grid.rows.is_empty() {
                        tr {
                            td {
                                colspan: "{grid.headers.len()}",
                                if report.error.as_ref().is_some_and(|s| !s.is_empty()) {
                                    "No report generated."
                                } else {
                                    "No material components in this scope."
                                }
                            }
                        }
                    } else {
                        for (i, row) in grid.rows.iter().enumerate() {
                            tr {
                                key: "{report.revision}:{i}",
                                for cell in row { td { "{cell}" } }
                            }
                        }
                    }
                }
            }
        }
    }
}
