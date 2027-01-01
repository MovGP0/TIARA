use super::focus;
use dioxus::prelude::*;
use serde::Deserialize;
use std::cmp::Reverse;

crate::instrument_view!(RecoveryHistory, Snapshot, String, render);

#[derive(Deserialize)]
struct Snapshot {
    selected: Option<String>,
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    name: String,
    source: String,
    kind: String,
    interrupted: bool,
    saved_at: i64,
    timestamp: String,
}

fn render(view: &Snapshot, send: Callback<String>) -> Element {
    let mut entries: Vec<_> = view.entries.iter().collect();
    entries.sort_by_key(|entry| Reverse((entry.interrupted, entry.saved_at)));
    let current = entries
        .iter()
        .find(|e| Some(&e.id) == view.selected.as_ref())
        .or_else(|| entries.first());
    let initial = current
        .filter(|e| Some(&e.id) != view.selected.as_ref())
        .map(|e| e.id.clone());
    use_effect(use_reactive((&initial,), move |(id,)| {
        if let Some(id) = id {
            send.call(id);
        }
    }));
    rsx! {
        if let Some(first) = entries.first() {
            p {
                if first.interrupted { "TIARA found work from an interrupted session. " }
                "Choose a copy to open. The original stays unchanged. Use "
                strong { "Save As" }
                " to keep the recovered document."
            }
            div {
                class: "recovery-list",
                role: "radiogroup",
                aria_label: "Autosave history",
                for entry in &entries {
                    {entry_row(entry, current.is_some_and(|e| e.id == entry.id), send)}
                }
            }
        } else {
            p { "No autosave copies are available. Save a schematic or board with a name other than Noname. You can set the autosave interval in Editor Options." }
        }
    }
}

fn entry_row(entry: &Entry, checked: bool, send: Callback<String>) -> Element {
    let id = entry.id.clone();
    rsx! {
        label {
            key: "{entry.id}",
            input {
                r#type: "radio",
                name: "autosave-copy",
                checked,
                onmounted: move |event| if checked { focus(event); },
                onchange: move |_| send.call(id.clone()),
            }
            span {
                span {
                    class: "recovery-heading",
                    strong { "{entry.name}" }
                    time { "{entry.timestamp}" }
                }
                span { class: "recovery-source", "{entry.source}" }
                span {
                    class: "recovery-kind",
                    if entry.kind == "board" { "PCB board" } else { "Schematic" }
                    if entry.interrupted { b { "Interrupted session" } }
                }
            }
        }
    }
}
