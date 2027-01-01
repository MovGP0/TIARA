use super::WizardMessage;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

const PAGE_SIZE: usize = 100;

#[derive(Default, Deserialize)]
pub(super) struct Results {
    page: Option<Page>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Page {
    rows: Vec<Row>,
    total: usize,
}

#[derive(Deserialize)]
struct Row {
    id: u64,
    name: String,
    library: String,
    record: Option<u64>,
    unavailable: Option<bool>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Kind {
    Shape,
    Footprint,
}

#[component]
pub(super) fn Picker(kind: Kind, send: Callback<WizardMessage>) -> Element {
    let source = use_context::<Signal<super::Snapshot>>();
    let snapshot = source.read();
    let (view, selected) = match kind {
        Kind::Shape => (&snapshot.shapes, snapshot.shape),
        Kind::Footprint => (&snapshot.footprints, snapshot.footprint),
    };
    use_effect(move || {
        send.call(WizardMessage::SearchQuery {
            picker: kind,
            query: String::new(),
            offset: 0,
            reset: false,
        });
    });
    let mut query = use_signal(String::new);
    let mut offset = use_signal(|| 0_usize);
    let shapes = kind == Kind::Shape;
    let noun = if shapes { "shapes" } else { "footprints" };
    let start = offset();
    let mut search = move |text: String, next| {
        offset.set(next);
        query.set(text.clone());
        send.call(WizardMessage::SearchQuery {
            picker: kind,
            reset: true,
            query: text,
            offset: next,
        });
    };
    let mut previous = search;
    let mut next = search;
    rsx! {
        div {
            class: "pcw-picker",
            input {
                r#type: "search",
                aria_label: "Search {noun}",
                placeholder: "Search {noun}",
                maxlength: "200",
                value: "{query}",
                oninput: move |event| search(event.value(), 0),
                onkeydown: move |event| {
                    if event.key() == Key::Enter { event.prevent_default(); }
                },
            }
            if let Some(error) = &view.error {
                p { role: "alert", "{error}" }
            } else if let Some(page) = &view.page {
                if page.rows.is_empty() {
                    p { "No matching {noun}." }
                } else {
                    {results(page, kind, selected, send)}
                }
                if page.total > PAGE_SIZE {
                    div {
                        class: "pcw-row",
                        button {
                            r#type: "button",
                            aria_label: "Previous {noun}",
                            disabled: start == 0,
                            onclick: move |_| previous(query(), start.saturating_sub(PAGE_SIZE)),
                            "Previous"
                        }
                        small { "{start+1}–{start+page.rows.len()} of {page.total}" }
                        button {
                            r#type: "button",
                            aria_label: "Next {noun}",
                            disabled: start + PAGE_SIZE >= page.total,
                            onclick: move |_| next(query(), start + PAGE_SIZE),
                            "Next"
                        }
                    }
                }
            } else {
                p { role: "status", "Searching…" }
            }
        }
    }
}

fn results(
    page: &Page,
    kind: Kind,
    selected: Option<u64>,
    send: Callback<WizardMessage>,
) -> Element {
    let shapes = kind == Kind::Shape;
    let ids: Vec<_> = page.rows.iter().map(|row| row.id).collect();
    rsx! {
        select {
            size: if shapes { "5" } else { "3" },
            aria_label: if shapes { "DDB shapes" } else { "Session footprints" },
            value: selected.map_or_else(String::new, |id| id.to_string()),
            onchange: move |event| {
                let id = event.value().parse::<u64>().ok();
                send.call(WizardMessage::ChooseEvent {
                    picker: kind,
                    id: id.filter(|value| ids.contains(value)),
                });
            },
            option {
                value: "",
                disabled: true,
                hidden: true,
                selected: selected.is_none(),
                "Choose a result"
            }
            for row in &page.rows {
                option {
                    key: "{row.id}",
                    value: "{row.id}",
                    disabled: row.unavailable.unwrap_or_default(),
                    selected: selected == Some(row.id),
                    if !shapes { "{row.library}:" }
                    "{row.name}"
                    if let Some(record) = row.record { " · #{record}" }
                }
            }
        }
    }
}
