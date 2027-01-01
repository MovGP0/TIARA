use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::borrow::Cow;

crate::instrument_view!(NetlistFindWindow, Search, SearchCommand, render);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Search {
    id: String,
    blocked: bool,
    replacing: bool,
    can_replace: bool,
    options: Options,
    outcome: Option<Outcome>,
    query: String,
    replacement_count: Option<usize>,
    error: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Options {
    query: String,
    replacement: Option<String>,
    case_sensitive: bool,
    whole_word: bool,
    direction: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Outcome {
    Found,
    NotFound,
    Replaced,
}

#[derive(Serialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "The search bridge uses command tags"
)]
enum SearchCommand {
    MountCommand,
    CloseCommand,
    FindCommand,
    ReplaceCommand { mode: &'static str },
    EditCommand { patch: Value },
}

fn fields(search: &Search, send: Callback<SearchCommand>) -> Element {
    let edit = move |patch| send.call(SearchCommand::EditCommand { patch });
    let options = &search.options;
    let id = &search.id;
    rsx! {
        fieldset {
            disabled: search.blocked,
            label {
                r#for: "{id}-query",
                "Find what"
            }
            input {
                id: "{id}-query",
                value: "{options.query}",
                oninput: move |event| edit(json!({ "query": event.value() })),
            }
            if search.replacing {
                label {
                    r#for: "{id}-replacement",
                    "Replace with"
                }
                input {
                    id: "{id}-replacement",
                    value: options.replacement.as_deref().unwrap_or_default(),
                    oninput: move |event| edit(json!({ "replacement": event.value() })),
                }
            }
            label {
                input {
                    r#type: "checkbox",
                    checked: options.case_sensitive,
                    onchange: move |event| edit(json!({ "caseSensitive": event.checked() })),
                }
                "Match case"
            }
            label {
                input {
                    r#type: "checkbox",
                    checked: options.whole_word,
                    onchange: move |event| edit(json!({ "wholeWord": event.checked() })),
                }
                "Whole words only"
            }
            if !search.replacing {
                fieldset {
                    class: "netlist-find-direction",
                    legend { "Direction" }
                    for (direction, label) in [("backward", "Up"), ("forward", "Down")] {
                        label {
                            input {
                                r#type: "radio",
                                name: "{id}-direction",
                                checked: options.direction.as_deref() == Some(direction),
                                onchange: move |_| edit(json!({ "direction": direction })),
                            }
                            "{label}"
                        }
                    }
                }
            }
        }
    }
}

fn render(search: &Search, send: Callback<SearchCommand>) -> Element {
    let empty = search.options.query.is_empty();
    let disabled = search.blocked || empty;
    let status: Cow<'_, str> = match search.outcome {
        Some(Outcome::NotFound) => format!("Not found: {}", search.query).into(),
        Some(Outcome::Replaced) => format!(
            "Replaced {} match(es).",
            search.replacement_count.unwrap_or_default()
        )
        .into(),
        Some(Outcome::Found) => "Match selected in the netlist source.".into(),
        None => "Search from the source caret or selection.".into(),
    };
    rsx! {
        form {
            onmounted: move |_| send.call(SearchCommand::MountCommand),
            onsubmit: move |event| {
                event.prevent_default();
                if !disabled {
                    send.call(SearchCommand::FindCommand);
                }
            },
            {fields(search, send)}
            p {
                role: "status",
                "{status}"
            }
            if !search.error.is_empty() {
                p {
                    class: "dialog-error",
                    role: "alert",
                    "{search.error}"
                }
            }
            footer {
                button {
                    r#type: "button",
                    disabled: search.blocked,
                    onclick: move |_| send.call(SearchCommand::CloseCommand),
                    "Cancel"
                }
                if search.replacing {
                    for (mode, label) in [("one", "Replace"), ("all", "Replace All")] {
                        button {
                            r#type: "button",
                            disabled: !search.can_replace || empty,
                            onclick: move |_| send.call(SearchCommand::ReplaceCommand { mode }),
                            "{label}"
                        }
                    }
                }
                button {
                    r#type: "submit",
                    class: "primary",
                    disabled,
                    "Find Next"
                }
            }
        }
    }
}
