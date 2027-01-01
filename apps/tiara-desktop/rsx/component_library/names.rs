use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Deserialize)]
struct Snapshot {
    rows: Vec<Row>,
    hint: String,
    swap: String,
    reason: String,
}

#[derive(Deserialize)]
struct Row {
    id: u64,
    class: i64,
    component: String,
    label: String,
    unit: u64,
    footprint: String,
    restriction: Option<String>,
    swapped: Option<bool>,
}

impl Row {
    fn related(&self, other: &Self) -> bool {
        self.id == other.id
            || (!self.label.is_empty()
                && self.label == other.label
                && self.component == other.component
                && self.class == other.class
                && self.unit != other.unit)
    }

    fn key(&self) -> (i64, &str, &str, Option<u64>) {
        (
            self.class,
            &self.component,
            &self.label,
            self.label.is_empty().then_some(self.id),
        )
    }

    fn restriction(&self) -> Option<&str> {
        self.restriction
            .as_deref()
            .filter(|reason| !reason.is_empty())
    }
}

struct Group {
    first: u64,
    linked: bool,
    swapped: bool,
}

impl Snapshot {
    fn cues(&self) -> HashMap<u64, &'static str> {
        let mut groups = HashMap::new();
        for row in &self.rows {
            let group = groups.entry(row.key()).or_insert(Group {
                first: row.unit,
                linked: false,
                swapped: false,
            });
            group.linked |= row.unit != group.first;
            group.swapped |= row.swapped.unwrap_or_default();
        }
        self.rows
            .iter()
            .filter_map(|row| {
                let group = &groups[&row.key()];
                let text = if row.swapped.unwrap_or_default() {
                    "Saved pad swaps"
                } else if group.swapped && group.linked {
                    "Linked to swapped unit"
                } else if group.linked || row.unit > 1 {
                    "Multi-unit package"
                } else {
                    return None;
                };
                Some((row.id, text))
            })
            .collect()
    }
}

#[derive(Clone, Serialize)]
struct Change {
    id: u64,
    previous: String,
    footprint: String,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum NameEvent {
    Locate { ids: Vec<u64> },
    Draft { changes: Vec<Change> },
    Error { message: String },
}

crate::instrument_view!(FootprintNameEditor, Snapshot, NameEvent, render);

#[derive(Clone, Copy)]
struct Editor {
    state: Signal<Snapshot>,
    draft: Signal<Vec<Change>>,
    send: Callback<NameEvent>,
}

impl Editor {
    fn change(mut self, index: usize, footprint: &str) {
        let state = self.state.peek();
        let row = &state.rows[index];
        let mut changes = self.draft.peek().clone();
        for target in state.rows.iter().filter(|target| row.related(target)) {
            if let Some(reason) = target.restriction() {
                self.send.call(NameEvent::Error {
                    message: reason.into(),
                });
                return;
            }
            if let Some(i) = changes.iter().position(|change| change.id == target.id) {
                if changes[i].previous == footprint {
                    changes.remove(i);
                } else {
                    footprint.clone_into(&mut changes[i].footprint);
                }
            } else if target.footprint != footprint {
                changes.push(Change {
                    id: target.id,
                    previous: target.footprint.clone(),
                    footprint: footprint.into(),
                });
            }
        }
        self.draft.set(changes.clone());
        self.send.call(NameEvent::Draft { changes });
    }

    fn locate(self, index: usize) {
        let state = self.state.peek();
        let row = &state.rows[index];
        let ids = state
            .rows
            .iter()
            .filter(|target| row.related(target))
            .map(|target| target.id)
            .collect();
        self.send.call(NameEvent::Locate { ids });
    }
}

fn render(view: &Snapshot, send: Callback<NameEvent>) -> Element {
    let editor = Editor {
        state: use_context::<Signal<Snapshot>>(),
        draft: use_signal(Vec::new),
        send,
    };
    let cues = view.cues();
    let first = view.rows.iter().position(|row| row.restriction().is_none());
    rsx! {
        if cues.is_empty() {
            p { "Enter footprint names for this sheet. Pad connections depend on the selected PCB library." }
        } else {
            p {
                id: "{view.swap}",
                "For marked rows, the active PCB library must map both the current and replacement footprints. TIARA checks all units and saved pad swaps together."
            }
        }
        div {
            class: "footprint-list",
            table {
                thead {
                    tr { th { "Label" } th { "Footprint name" } th { aria_label: "Actions" } }
                }
                tbody {
                    for (index, row) in view.rows.iter().enumerate() {
                        tr {
                            key: "{row.id}",
                            {fields(row, index, editor, &view.swap, cues.get(&row.id).copied(), first == Some(index))}
                        }
                    }
                }
            }
        }
        p {
            id: "{view.hint}",
            class: "renumber-scope",
            "{view.reason}"
        }
    }
}

fn fields(
    row: &Row,
    index: usize,
    editor: Editor,
    swap: &str,
    cue: Option<&str>,
    first: bool,
) -> Element {
    let label = if row.label.is_empty() {
        format!("{} #{}", row.component, row.id)
    } else {
        row.label.clone()
    };
    let name = if row.unit > 1 {
        format!("{label} unit {}", row.unit)
    } else {
        label.clone()
    };
    let description = cue.map(|_| format!("{swap}-{} {swap}", row.id));
    let limit = 251_i64 - i64::try_from(row.component.encode_utf16().count()).unwrap_or_default();
    let draft = editor.draft.read();
    let value = draft
        .iter()
        .find(|c| c.id == row.id)
        .map_or(&row.footprint, |c| &c.footprint);
    rsx! {
        th {
            scope: "row",
            "{label}"
            small { "{row.component} · Unit {row.unit}" }
        }
        td {
            input {
                aria_label: "Footprint for {name}",
                disabled: row.restriction().is_some(),
                aria_describedby: description,
                placeholder: "Unassigned",
                spellcheck: "false",
                autocomplete: "off",
                title: "Up to {limit} ASCII characters. Leave out the component suffix.",
                value: "{value}",
                onmounted: move |event| async move {
                    if first { let _ = event.set_focus(true).await; }
                },
                oninput: move |event| editor.change(index, &event.value()),
            }
            if let Some(text) = cue {
                small {
                    id: "{swap}-{row.id}",
                    class: "swap-cue",
                    "{text}"
                }
            }
            if let Some(reason) = row.restriction() {
                small { "{reason}" }
            }
        }
        td {
            button {
                r#type: "button",
                aria_label: "Locate {name}",
                onclick: move |_| editor.locate(index),
                "Locate"
            }
        }
    }
}
