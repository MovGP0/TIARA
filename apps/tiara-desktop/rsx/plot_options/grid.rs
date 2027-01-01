use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(GridDialog, Snapshot, GridCommand, render);

#[derive(Deserialize)]
struct Binding {
    index: usize,
    x: usize,
    y: usize,
    horizontal: String,
    vertical: String,
    curves: Vec<String>,
}

impl Binding {
    fn title(&self) -> String {
        let label = |title: &str, axis: char, id: usize| {
            if title.is_empty() {
                format!("{axis} {id}")
            } else {
                title.into()
            }
        };
        format!(
            "{} / {}",
            label(&self.horizontal, 'X', self.x),
            label(&self.vertical, 'Y', self.y),
        )
    }
}

#[derive(Deserialize)]
struct Slot {
    index: Option<usize>,
    label: String,
}

#[derive(Deserialize)]
struct Snapshot {
    slots: Vec<Slot>,
    bindings: Vec<Binding>,
    visible: bool,
    submit: usize,
}

#[derive(Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum GridCommand {
    Clear,
    Apply {
        slot: usize,
        #[serde(skip_serializing_if = "Option::is_none")]
        target: Option<usize>,
        visible: bool,
    },
}

struct Draft {
    slot: usize,
    target: Option<usize>,
    visible: bool,
}

fn render(snapshot: &Snapshot, send: Callback<GridCommand>) -> Element {
    let source = use_context::<Signal<Snapshot>>();
    let mut state = use_signal(|| Draft {
        slot: 0,
        target: snapshot.slots.first().and_then(|slot| slot.index),
        visible: snapshot.visible,
    });
    let mut submitted = use_signal(|| 0);
    // A staged reference can succeed even if changing visibility fails.
    // Keep the draft and refresh just the slot labels on that acknowledgement.
    use_effect(move || {
        let submit = source.read().submit;
        if submit != *submitted.peek() {
            submitted.set(submit);
            let draft = state.peek();
            send.call(GridCommand::Apply {
                slot: draft.slot,
                target: draft.target,
                visible: draft.visible,
            });
        }
    });
    let draft = state.read();
    let first = snapshot.slots.len() > 1;
    rsx! {
        label {
            class: "dialog-check",
            input {
                r#type: "checkbox",
                checked: draft.visible,
                onchange: move |event| state.write().visible = event.checked(),
            }
            "Display grid on this page"
        }
        if first {
            label {
                class: "dialog-field",
                "Grid slot"
                select {
                    aria_label: "Grid slot",
                    value: "{draft.slot}",
                    onmounted: super::focus,
                    onchange: move |event| {
                        if let Ok(index) = event.value().parse::<usize>()
                            && let Some(slot) = source.peek().slots.get(index)
                        {
                            let mut draft = state.write();
                            draft.slot = index;
                            draft.target = slot.index;
                            send.call(GridCommand::Clear);
                        }
                    },
                    for (i, slot) in snapshot.slots.iter().enumerate() {
                        option {
                            value: "{i}",
                            selected: i == draft.slot,
                            "{i + 1} · {slot.label}"
                        }
                    }
                }
            }
        }
        fieldset {
            class: "dialog-options",
            legend { "Reference axes for this diagram" }
            if let Some(slot) = snapshot.slots.get(draft.slot).filter(|s| s.index.is_none()) {
                label {
                    input {
                        r#type: "radio",
                        name: "grid-reference",
                        checked: draft.target.is_none(),
                        onmounted: move |event| if !first { super::focus(event); },
                        onchange: move |_| state.write().target = None,
                    }
                    "{slot.label}"
                }
            }
            {references(snapshot, state, send)}
        }
        p {
            class: "presentation-hint",
            "Grid lines follow the selected tick marks. Each channel keeps its own axes and recorded samples."
        }
    }
}

fn references(
    snapshot: &Snapshot,
    mut state: Signal<Draft>,
    send: Callback<GridCommand>,
) -> Element {
    let draft = state.read();
    let focus_first = snapshot.slots.len() == 1 && snapshot.slots[0].index.is_some();
    rsx! {
        for (i, binding) in snapshot.bindings.iter().enumerate() {
            {
                let index = binding.index;
                rsx! {
                    label {
                        key: "{index}",
                        input {
                            r#type: "radio",
                            name: "grid-reference",
                            checked: draft.target == Some(index),
                            onmounted: move |event| if focus_first && i == 0 { super::focus(event); },
                            onchange: move |_| {
                                state.write().target = Some(index);
                                send.call(GridCommand::Clear);
                            },
                        }
                        span {
                            strong { {binding.title()} }
                            br {}
                            {binding.curves.join(", ")}
                        }
                    }
                }
            }
        }
    }
}
