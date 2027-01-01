use super::count;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

crate::instrument_view!(
    ReconciliationDialog,
    Snapshot,
    ReconciliationCommand,
    render
);

#[derive(Deserialize)]
struct Row {
    id: u64,
    reference: String,
    name: String,
    modified: String,
    parts: usize,
    reason: Option<String>,
    recommended: bool,
}

impl Row {
    fn reason(&self) -> Option<&str> {
        self.reason.as_deref().filter(|s| !s.is_empty())
    }

    fn newer(&self) -> bool {
        self.recommended && self.reason().is_none()
    }
}

#[derive(Deserialize)]
struct Snapshot {
    name: String,
    file: Option<String>,
    current: Vec<Row>,
    selected: Vec<Row>,
    changed: HashSet<u64>,
    picked: bool,
    revision: u64,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum ReconciliationCommand {
    Pick,
    Stage { ids: Vec<u64> },
}

fn block(row: &Row, staged: bool) -> Element {
    let parts = count(row.parts, "part");
    rsx! {
        span {class:"reconcile-block",
            span {
                strong {"{row.reference}"}
                " {row.name}"
                if staged {b {"Staged"}}
                if row.newer() {b {"Newer"}}
            }
            small {"{parts} · {row.modified}"}
            if let Some(reason)=row.reason() {small {"{reason}"}}
        }
    }
}

fn candidate(row: &Row, mut checked: Signal<Vec<u64>>) -> Element {
    let id = row.id;
    rsx! {
        li {
            label {
                input {
                    r#type:"checkbox",
                    disabled:row.reason().is_some(),
                    checked:checked.read().contains(&id),
                    onchange:move |event| {
                        let mut ids=checked.write();
                        if event.checked() {
                            if !ids.contains(&id) { ids.push(id); }
                        } else {
                            ids.retain(|&other|other!=id);
                        }
                    },
                }
                {block(row,false)}
            }
        }
    }
}

fn render(view: &Snapshot, send: Callback<ReconciliationCommand>) -> Element {
    let mut checked = use_signal(Vec::new);
    let recommended = view
        .selected
        .iter()
        .filter(|row| view.picked && row.newer())
        .map(|r| r.id)
        .collect::<Vec<_>>();
    use_effect(use_reactive(
        (&view.revision, &recommended),
        move |(_, ids)| checked.set(ids),
    ));
    let staged = count(view.changed.len(), "block");
    let size = checked.read().len();
    let file = view.file.as_deref().filter(|s| !s.is_empty());
    let label = file.unwrap_or("Choose a circuit in the same format");
    rsx! {
        div {class:"reconcile-source",
            p {"Compare blocks by reference and name. Newer compatible blocks are checked automatically."}
            button {
                r#type:"button",
                class:"reconcile-picker",
                onmounted:move |event|async move {let _=event.set_focus(true).await;},
                onclick:move |_|send.call(ReconciliationCommand::Pick),
                "Choose circuit…"
            }
        }
        div {class:"reconcile-lists",
            section {aria_label:"Current circuit",
                h3 {"Current circuit"}
                p {title:"{view.name}","{view.name}"}
                ul {
                    tabindex:"0",
                    aria_label:"Working copy",
                    for row in &view.current {
                        li {{block(row,view.changed.contains(&row.id))}}
                    }
                    if view.current.is_empty() {li {"No editable blocks on this sheet."}}
                }
            }
            section {aria_label:"Selected circuit",
                h3 {"Selected circuit"}
                p {title:view.file.as_deref(),"{label}"}
                ul {
                    tabindex:"0",
                    aria_label:"Blocks to copy",
                    for row in &view.selected {
                        {candidate(row,checked)}
                    }
                    if view.selected.is_empty() {
                        li {
                            if file.is_some() {"No blocks in this circuit."}
                            else {"Choose a circuit to see its blocks."}
                        }
                    }
                }
            }
        }
        div {class:"reconcile-copy",
            span {role:"status","{staged} staged"}
            button {
                r#type:"button",
                disabled:size==0,
                onclick:move |_|send.call(ReconciliationCommand::Stage{ids:checked.read().clone()}),
                span {aria_hidden:"true","← "}
                "Copy selected"
                if size>0 {" ({size})"}
            }
        }
        p {"Copy selected blocks to stage them. OK applies only staged changes in one undo step. Cancel discards them."}
    }
}
