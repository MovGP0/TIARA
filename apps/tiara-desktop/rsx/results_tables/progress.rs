use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(AnalysisProgress, Snapshot, ProgressCommand, render);

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum Status {
    Running,
    Cancelling,
    Finishing,
}

#[derive(Deserialize)]
struct Snapshot {
    status: Status,
    error: String,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ProgressCommand {
    Cancel,
}

fn render(snapshot: &Snapshot, send: Callback<ProgressCommand>) -> Element {
    let status = match snapshot.status {
        Status::Running => "Running analysis…",
        Status::Cancelling => "Cancelling analysis…",
        Status::Finishing => "Finishing analysis…",
    };
    rsx! {
        header {
            h2 { span { role: "status", "{status}" } }
        }
        if !snapshot.error.is_empty() {
            p {
                class: "dialog-error",
                role: "alert",
                "{snapshot.error}"
            }
        }
        footer {
            progress {
                class: "toolbar-spacer",
                aria_label: "Analysis progress",
            }
            button {
                r#type: "button",
                disabled: snapshot.status != Status::Running,
                onmounted: move |event| {
                    spawn(async move { let _ = event.set_focus(true).await; });
                },
                onclick: move |_| send.call(ProgressCommand::Cancel),
                "Cancel analysis"
            }
        }
    }
}
