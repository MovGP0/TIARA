use super::focus;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(SpiceExportForm, Snapshot, ExportCommand, render);

#[derive(Deserialize)]
struct Snapshot {
    title: String,
    initial: Info,
    busy: bool,
    error: String,
    status: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    source_name: String,
    options: Options,
    targets: Vec<Choice>,
    blocked: Option<String>,
}

#[derive(Deserialize)]
struct Choice {
    target: String,
    label: String,
    reason: Option<String>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Options {
    target: String,
    macro_mode: String,
    transient: bool,
    dc_transfer: bool,
    ac_transfer: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum ExportCommand {
    Close,
    Export(Options),
}

fn render(view: &Snapshot, send: Callback<ExportCommand>) -> Element {
    let draft = use_signal(|| view.initial.options.clone());
    let blocked = view.initial.blocked.as_deref().unwrap_or_default();
    let disabled = view.busy || !blocked.is_empty();
    let error = if view.error.is_empty() {
        blocked
    } else {
        &view.error
    };
    rsx! {
        header {
            h2 { id: "{view.title}", "SPICE Export Options" }
            button {
                r#type: "button",
                disabled: view.busy,
                aria_label: "Close SPICE Export Options",
                onclick: move |_| send.call(ExportCommand::Close),
                "×"
            }
        }
        p { class: "spice-export-source", "{view.initial.source_name}" }
        form {
            onsubmit: move |event| {
                event.prevent_default();
                if !disabled { send.call(ExportCommand::Export(draft())); }
            },
            {fields(view, draft)}
            {help(&view.initial.targets, &draft.read().target)}
            if !error.is_empty() {
                p {
                    class: "dialog-error spice-export-message",
                    role: "alert",
                    "{error}"
                }
            }
            if !view.status.is_empty() {
                p {
                    class: "spice-export-message",
                    role: "status",
                    aria_live: "polite",
                    "{view.status}"
                }
            }
            footer {
                button {
                    r#type: "submit",
                    class: "primary",
                    disabled,
                    "Export…"
                }
                span { class: "toolbar-spacer" }
                button {
                    r#type: "button",
                    disabled: view.busy,
                    onclick: move |_| send.call(ExportCommand::Close),
                    "Cancel"
                }
            }
        }
    }
}

fn fields(view: &Snapshot, mut draft: Signal<Options>) -> Element {
    let options = draft.read();
    rsx! {
        fieldset {
            disabled: view.busy,
            class: "dialog-fields spice-export-fields",
            label {
                class: "dialog-field",
                "Target"
                select {
                    value: "{options.target}",
                    onmounted: focus,
                    onchange: move |event| draft.write().target = event.value(),
                    for choice in &view.initial.targets {
                        option {
                            value: "{choice.target}",
                            selected: choice.target == options.target,
                            disabled: choice.reason.as_ref().is_some_and(|s| !s.is_empty()),
                            title: choice.reason.as_deref(),
                            "{choice.label}"
                            if choice.reason.as_ref().is_some_and(|s| !s.is_empty()) {
                                " (not available yet)"
                            }
                        }
                    }
                }
            }
            fieldset {
                class: "spice-export-choices",
                legend { "SPICE macros exported by" }
                for (mode, caption) in [("reference", "Reference"), ("content", "Content")] {
                    label {
                        input {
                            r#type: "radio",
                            name: "{view.title}-macros",
                            value: mode,
                            checked: options.macro_mode == mode,
                            onchange: move |_| mode.clone_into(&mut draft.write().macro_mode),
                        }
                        "{caption}"
                    }
                }
            }
            fieldset {
                class: "spice-export-choices",
                legend { "Include analysis" }
                label {
                    input {
                        r#type: "checkbox",
                        checked: options.transient,
                        onchange: move |event| draft.write().transient = event.checked(),
                    }
                    "Transient"
                }
                label {
                    input {
                        r#type: "checkbox",
                        checked: options.dc_transfer,
                        onchange: move |event| draft.write().dc_transfer = event.checked(),
                    }
                    "DC Transfer"
                }
                label {
                    input {
                        r#type: "checkbox",
                        checked: options.ac_transfer,
                        onchange: move |event| draft.write().ac_transfer = event.checked(),
                    }
                    "AC Transfer"
                }
            }
        }
    }
}

fn help(targets: &[Choice], target: &str) -> Element {
    let available = targets
        .iter()
        .filter(|choice| choice.reason.as_ref().is_none_or(String::is_empty))
        .map(|choice| choice.label.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    let single = match target {
        "ltSpice" => Some("LTspice"),
        "xyce" => Some("Xyce"),
        _ => None,
    };
    rsx! {
        p {
            class: "spice-export-help",
            "Owned stock export supports resistors, inductors, capacitors, voltage sources and GND. Available formats: {available}. Other components remain unavailable."
        }
        if let Some(name) = single {
            p {
                class: "spice-export-help",
                "For {name}, select at most one analysis. Clear the other analysis selections before exporting."
            }
        }
        if target == "simplis" {
            p {
                class: "spice-export-help",
                "SIMPLIS supports stock circuit and transient export. DC sweeps are unavailable. AC requires a configured periodic operating point (POP) with a trigger gate. Clear DC and AC transfer before exporting."
            }
        }
    }
}
