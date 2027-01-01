use super::focus;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(LtspiceImportFields, Snapshot, ImportCommand, render);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    id: String,
    file_name: String,
    busy: bool,
    message: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum ImportCommand {
    Browse,
    Edit(String),
}

fn render(view: &Snapshot, send: Callback<ImportCommand>) -> Element {
    let message = if view.message.is_empty() {
        if view.busy { "Working…" } else { "\u{a0}" }
    } else {
        view.message.as_str()
    };
    rsx! {
        label {
            class: "dialog-field",
            r#for: "{view.id}-file",
            "File name"
            input {
                id: "{view.id}-file",
                value: "{view.file_name}",
                onmounted: focus,
                oninput: move |event| send.call(ImportCommand::Edit(event.value())),
            }
        }
        button {
            r#type: "button",
            disabled: view.busy,
            onclick: move |_| send.call(ImportCommand::Browse),
            "Select file"
        }
        fieldset {
            class: "dialog-options",
            legend { "Messages" }
            p {
                role: "status",
                aria_live: "polite",
                "{message}"
            }
        }
        p {
            class: "dialog-hint",
            "Symbol and pin conversion is incomplete. Named nets and SPICE directives are not imported yet."
        }
    }
}
