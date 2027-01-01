use super::focus;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(TinaImportFields, Snapshot, TinaCommand, render);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    id: String,
    info: Choices,
    browse_revision: usize,
    status: String,
    count: Option<usize>,
}

#[derive(Deserialize)]
struct Choices {
    installations: Vec<Installation>,
    browsed: Option<Installation>,
}

#[derive(Deserialize)]
struct Installation {
    name: String,
    hint: String,
    available: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
struct ImportQuery {
    selection: usize,
    include_examples: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum TinaCommand {
    Browse,
    Request(Option<ImportQuery>),
}

fn render(view: &Snapshot, send: Callback<TinaCommand>) -> Element {
    let mut selected = use_signal(|| None::<usize>);
    let mut examples = use_signal(|| false);
    let browse = view.info.installations.len();
    use_effect(use_reactive((&view.browse_revision,), move |(revision,)| {
        if revision != 0 {
            selected.set(Some(browse));
        }
    }));
    let selection = selected();
    let index = selection.map_or_else(|| "-1".to_owned(), |i| i.to_string());
    let current = selection.and_then(|i| {
        if i == browse {
            view.info.browsed.as_ref()
        } else {
            view.info.installations.get(i)
        }
    });
    let request = selection
        .filter(|_| current.is_some_and(|item| item.available))
        .map(|selection| ImportQuery {
            selection,
            include_examples: examples(),
        });
    use_effect(use_reactive((&request,), move |(value,)| {
        send.call(TinaCommand::Request(value));
    }));
    if let Some(count) = view.count {
        let noun = if count == 1 { "file" } else { "files" };
        return rsx! { p { role: "status", "{count} {noun} copied. Open Library Import.log?" } };
    }
    let browsed = view.info.browsed.as_ref();
    let name = browsed.map_or("Browse for another TINA installation…", |item| {
        item.name.as_str()
    });
    rsx! {
        label {
            class: "dialog-field",
            r#for: "{view.id}-installations",
            "Earlier TINA installation"
            select {
                id: "{view.id}-installations",
                size: "5",
                value: "{index}",
                onmounted: focus,
                onchange: move |event| selected.set(event.value().parse().ok()),
                ondoubleclick: move |_| if selected() == Some(browse) { send.call(TinaCommand::Browse); },
                option {
                    value: "-1",
                    hidden: true,
                    selected: selection.is_none(),
                }
                for (i, item) in view.info.installations.iter().enumerate() {
                    option {
                        value: "{i}",
                        selected: selection == Some(i),
                        title: "{item.hint}",
                        "{item.name}"
                    }
                }
                option {
                    value: "{browse}",
                    selected: selection == Some(browse),
                    title: browsed.map(|item| item.hint.as_str()),
                    "{name}"
                }
            }
        }
        button {
            r#type: "button",
            onclick: move |_| send.call(TinaCommand::Browse),
            "Browse…"
        }
        label {
            class: "dialog-check",
            input {
                r#type: "checkbox",
                checked: examples(),
                onchange: move |event| examples.set(event.checked()),
            }
            "Include Examples and Designs"
        }
        if !view.status.is_empty() {
            p { role: "status", "{view.status}" }
        }
    }
}
