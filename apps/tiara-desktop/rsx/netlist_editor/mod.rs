use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

crate::instrument_view!(NetlistEditorWindow, Editor, Command, render);
crate::instrument_view!(NetlistEditorControls, Controls, Command, controls);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Controls {
    docked: bool,
    blocked: bool,
    can_close: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Editor {
    toolbar: Vec<Button>,
    #[serde(flatten)]
    file: FileState,
    blocked: bool,
    busy: bool,
    error: String,
    pending_edits: usize,
    findings: Option<Vec<Finding>>,
    warnings_visible: bool,
    compilation: Option<String>,
    search: Option<SearchOutcome>,
    #[serde(default)]
    query: String,
    replacement_count: Option<usize>,
    modal: Option<Modal>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FileState {
    #[serde(rename = "fileName")]
    name: String,
    modified: bool,
    #[serde(rename = "fileOutcome")]
    outcome: Option<FileOutcome>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Modal {
    Parameters,
    External,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum FileOutcome {
    Saved,
    Opened,
    Cancelled,
    Failed,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum SearchOutcome {
    NotFound,
    Found,
    Replaced,
}

#[derive(Deserialize)]
struct Button {
    id: String,
    label: String,
    title: String,
    disabled: bool,
}

#[derive(Deserialize)]
struct Finding {
    severity: String,
    message: String,
    targets: Vec<Target>,
}

#[derive(Deserialize)]
struct Target {
    line: usize,
    column: usize,
}

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "The window bridge uses explicit command tags"
)]
enum Command {
    ToggleDockCommand,
    CloseCommand,
    ToolbarCommand { index: usize },
    DismissFindingsCommand,
    ShowFindingCommand { row: usize, target: usize },
    FinishModalCommand,
}

fn controls(view: &Controls, send: Callback<Command>) -> Element {
    let (label, path) = if view.docked {
        ("Undock", "M7 3H2v11h11V9 M8 8l6-6 M8 2h6v6")
    } else {
        ("Dock", "M2 2h12v12H2z M2 6h12 M6 6v8")
    };
    rsx! {
        button {
            r#type: "button",
            class: "netlist-toggle-dock",
            disabled: view.blocked,
            aria_label: "{label} Netlist Editor",
            onmousedown: move |event| event.prevent_default(),
            onclick: move |_| send.call(Command::ToggleDockCommand),
            svg {
                width: "16",
                height: "16",
                view_box: "0 0 16 16",
                "aria-hidden": "true",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.25",
                path { d: path }
            }
            "{label}"
        }
        button {
            r#type: "button",
            disabled: !view.can_close,
            aria_label: "Close Netlist Editor",
            onclick: move |_| send.call(Command::CloseCommand),
            "×"
        }
    }
}

fn status(view: &Editor) -> Cow<'_, str> {
    if view.busy {
        return "Applying editor changes…".into();
    }
    if view.error.is_empty() && view.pending_edits == 0 {
        if let Some(findings) = &view.findings {
            let errors = findings
                .iter()
                .filter(|item| item.severity == "error")
                .count();
            let warnings = findings.len() - errors;
            let error_suffix = if errors == 1 { "" } else { "s" };
            let warning_suffix = if warnings == 1 { "" } else { "s" };
            return format!("Electrical rules check complete: {errors} error{error_suffix}, {warnings} warning{warning_suffix}").into();
        }
        if let Some(message) = &view.compilation {
            return message.as_str().into();
        }
    }
    match view.file.outcome {
        Some(FileOutcome::Saved) => format!("Saved {}", view.file.name).into(),
        Some(FileOutcome::Opened) => format!("Opened {}", view.file.name).into(),
        Some(FileOutcome::Cancelled) => "File operation cancelled.".into(),
        Some(FileOutcome::Failed) | None => match view.search {
            Some(SearchOutcome::NotFound) => format!("Not found: {}", view.query).into(),
            Some(SearchOutcome::Replaced) => format!(
                "Replaced {} match(es).",
                view.replacement_count.unwrap_or_default()
            )
            .into(),
            Some(SearchOutcome::Found) => "Match selected in the netlist source.".into(),
            None => "Netlist text is separate from the schematic.".into(),
        },
    }
}

fn rules(findings: &[Finding], blocked: bool, send: Callback<Command>) -> Element {
    rsx! {
        aside {
            class: "netlist-erc",
            aria_label: "Electrical rules check",
            header {
                h3 { "Electrical rules" }
                button {
                    r#type: "button",
                    aria_label: "Close electrical rules",
                    onclick: move |_| send.call(Command::DismissFindingsCommand),
                    "×"
                }
            }
            p { "Flat netlist · Untyped pins use passive rules" }
            ol {
                for (row, item) in findings.iter().enumerate() {
                    li {
                        strong {
                            class: "{item.severity}",
                            "{item.severity}"
                        }
                        span { "{item.message}" }
                        div {
                            for (target, location) in item.targets.iter().enumerate() {
                                button {
                                    r#type: "button",
                                    disabled: blocked,
                                    onclick: move |_| send.call(Command::ShowFindingCommand { row, target }),
                                    "Line {location.line}, col {location.column}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn render(view: &Editor, send: Callback<Command>) -> Element {
    let findings = view.findings.as_deref().unwrap_or_default();
    let hidden = !view.warnings_visible || (!findings.is_empty() && view.error.is_empty());
    let suffix = if view.file.modified { " *" } else { "" };
    let message = status(view);
    rsx! {
        div {
            class: "netlist-editor-toolbar",
            role: "toolbar",
            aria_label: "Netlist Editor toolbar",
            for (index, button) in view.toolbar.iter().enumerate() {
                button {
                    key: "{button.id}",
                    r#type: "button",
                    "data-control": "NetlistEditor.BtnPanel.{button.id}",
                    aria_label: "{button.label}",
                    title: "{button.title}",
                    disabled: button.disabled,
                    onclick: move |_| send.call(Command::ToolbarCommand { index }),
                    span { "data-rsx-slot": "{button.id}" }
                }
            }
        }
        div {
            class: "netlist-editor-filename",
            "{view.file.name}{suffix}"
        }
        div {
            class: "netlist-source-and-results",
            div { "data-rsx-slot": "source" }
            if !findings.is_empty() {
                {rules(findings, view.blocked, send)}
            }
            div { "data-rsx-slot": "voltages" }
        }
        section {
            class: "netlist-editor-messages",
            aria_label: "Netlist messages",
            hidden: hidden,
            h3 { "Messages" }
            if !view.error.is_empty() {
                p {
                    class: "dialog-error",
                    role: "alert",
                    "{view.error}"
                }
            } else if view.findings.as_ref().is_some_and(Vec::is_empty) {
                p { "No electrical rule violations in the flat netlist. Untyped pins use passive rules." }
            } else {
                p { "No messages." }
            }
        }
        footer {
            span {
                role: "status",
                "{message}"
            }
        }
        if !view.error.is_empty() && !view.warnings_visible {
            p {
                class: "dialog-error",
                role: "alert",
                "{view.error}"
            }
        }
        if matches!(view.modal, Some(Modal::External)) && !view.busy {
            button {
                r#type: "button",
                onclick: move |_| send.call(Command::FinishModalCommand),
                "Return to Netlist Editor"
            }
        }
    }
}
