use super::focus;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(SequenceDialog, Snapshot, SequenceCommand, render);

#[derive(Clone, Deserialize, Serialize)]
struct Sequence {
    enabled: bool,
    text: String,
}

#[derive(Deserialize)]
struct Snapshot {
    initial: Sequence,
    loaded: Option<String>,
    revision: u32,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum SequenceCommand {
    LoadCommand,
    DraftEvent { values: Sequence, cleared: bool },
}

enum Edit {
    Enabled(bool),
    Text(String),
    Clear,
}

fn render(snapshot: &Snapshot, send: Callback<SequenceCommand>) -> Element {
    let mut draft = use_signal(|| snapshot.initial.clone());
    let edit = use_callback(move |change| {
        let mut values = draft.write();
        let cleared = matches!(change, Edit::Clear);
        match change {
            Edit::Enabled(enabled) => values.enabled = enabled,
            Edit::Text(text) => values.text = text,
            Edit::Clear => values.text.clear(),
        }
        send.call(SequenceCommand::DraftEvent {
            values: values.clone(),
            cleared,
        });
    });
    use_effect(use_reactive(
        (&snapshot.revision, &snapshot.loaded),
        move |(_, loaded)| {
            if let Some(text) = loaded {
                edit.call(Edit::Text(text));
            }
        },
    ));
    let values = draft.read();
    rsx! {
        div {
            class: "serial-row",
            label {
                input {
                    r#type: "checkbox",
                    checked: values.enabled,
                    onchange: move |event| edit.call(Edit::Enabled(event.checked())),
                }
                "Enable"
            }
            span { class: "toolbar-spacer" }
            button {
                r#type: "button",
                onclick: move |_| send.call(SequenceCommand::LoadCommand),
                "Load…"
            }
            button {
                r#type: "button",
                onclick: move |_| edit.call(Edit::Clear),
                "Clear"
            }
        }
        label {
            "Sequence"
            textarea {
                spellcheck: "false",
                value: "{values.text}",
                onmounted: focus,
                oninput: move |event| edit.call(Edit::Text(event.value())),
                placeholder: "0m, \"PING\\r\"\n10m, 0x41, 0x0d",
            }
        }
        p { "Start each line with the time in seconds (10m means 10 ms), then add quoted text or a list of bytes. Separate entries with commas." }
        p { "Save the sheet to keep this sequence, even when disabled. Enabled sequences run the next time you choose Connect with a TX input." }
        p { "The CR and LF options only affect manual sends." }
    }
}
