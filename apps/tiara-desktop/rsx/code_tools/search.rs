use super::focus;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(InterpreterSearch, Snapshot, SearchEvent, render);

#[derive(Clone, Default, Deserialize, Serialize)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent browser search options"
)]
#[serde(rename_all = "camelCase", default)]
struct Parameters {
    term: String,
    replacement: String,
    backward: bool,
    match_case: bool,
    words: bool,
    caret: bool,
    selected: bool,
}

#[derive(Deserialize)]
struct Snapshot {
    id: String,
    initial: Parameters,
    replace: bool,
    terms: Vec<String>,
    replacements: Vec<String>,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum SearchEvent {
    DraftEvent { values: Parameters },
}

#[derive(Clone, Copy)]
enum Field {
    Term,
    Replacement,
    Direction,
    Case,
    Words,
    Caret,
    Selected,
}

fn render(snapshot: &Snapshot, send: Callback<SearchEvent>) -> Element {
    let draft = use_signal(|| snapshot.initial.clone());
    let edit = move |field, event: FormEvent| {
        let mut draft = draft;
        let mut values = draft.write();
        match field {
            Field::Term => values.term = event.value(),
            Field::Replacement => values.replacement = event.value(),
            Field::Direction => values.backward = event.value() == "backward",
            Field::Case => values.match_case = event.checked(),
            Field::Words => values.words = event.checked(),
            Field::Caret => values.caret = event.checked(),
            Field::Selected => values.selected = event.checked(),
        }
        send.call(SearchEvent::DraftEvent {
            values: values.clone(),
        });
    };
    let values = draft.read();
    rsx! {
        label {
            "Search for"
            input {
                list: "{snapshot.id}-terms",
                value: "{values.term}",
                onmounted: focus,
                oninput: move |event| edit(Field::Term, event),
            }
        }
        datalist {
            id: "{snapshot.id}-terms",
            for term in &snapshot.terms {
                option { value: "{term}" }
            }
        }
        if snapshot.replace {
            label {
                "Replace with"
                input {
                    list: "{snapshot.id}-values",
                    value: "{values.replacement}",
                    oninput: move |event| edit(Field::Replacement, event),
                }
            }
            datalist {
                id: "{snapshot.id}-values",
                for replacement in &snapshot.replacements {
                    option { value: "{replacement}" }
                }
            }
        }
        label {
            "Direction"
            select {
                value: if values.backward { "backward" } else { "forward" },
                onchange: move |event| edit(Field::Direction, event),
                option {
                    value: "forward",
                    "Forward"
                }
                option {
                    value: "backward",
                    selected: values.backward,
                    "Backward"
                }
            }
        }
        for (field, label, checked) in [
            (Field::Case, "Match case", values.match_case),
            (Field::Words, "Whole words only", values.words),
            (Field::Caret, "Search from caret", values.caret),
            (Field::Selected, "Selected text only", values.selected),
        ] {
            label {
                class: "check",
                input {
                    r#type: "checkbox",
                    checked,
                    onchange: move |event| edit(field, event),
                }
                "{label}"
            }
        }
    }
}
