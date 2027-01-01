use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

const PAGE_SIZE: usize = 100;

#[derive(Deserialize)]
struct Snapshot {
    library: Option<String>,
    selected: Option<u64>,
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

#[derive(Serialize)]
#[serde(tag = "type")]
enum Message {
    SearchQuery { query: String, offset: usize },
    ChooseEvent { index: Option<usize> },
}

crate::instrument_view!(PartPicker, Snapshot, Message, render);

fn render(view: &Snapshot, send: Callback<Message>) -> Element {
    let mut query = use_signal(String::new);
    let mut offset = use_signal(|| 0_usize);
    let shapes = view.library.as_ref().is_some_and(|s| !s.is_empty());
    let noun = if shapes { "shapes" } else { "footprints" };
    let start = offset();
    let mut search = move |text: String, next| {
        offset.set(next);
        query.set(text.clone());
        send.call(Message::SearchQuery {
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
                    {results(page, shapes, view.selected, send)}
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

fn results(page: &Page, shapes: bool, selected: Option<u64>, send: Callback<Message>) -> Element {
    let ids: Vec<_> = page.rows.iter().map(|row| row.id).collect();
    rsx! {
        select {
            size: if shapes { "5" } else { "3" },
            aria_label: if shapes { "DDB shapes" } else { "Session footprints" },
            value: selected.map_or_else(String::new, |id| id.to_string()),
            onchange: move |event| {
                let id = event.value().parse::<u64>().ok();
                send.call(Message::ChooseEvent { index: ids.iter().position(|&i| Some(i) == id) });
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
