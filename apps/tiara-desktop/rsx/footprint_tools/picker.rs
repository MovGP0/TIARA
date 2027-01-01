use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Row {
    id: u64,
    library: String,
    name: String,
    record: Option<u64>,
    #[serde(default)]
    unavailable: bool,
}

#[derive(Deserialize)]
struct Page {
    rows: Vec<Row>,
    total: usize,
}

#[derive(Serialize, Deserialize, PartialEq, Eq, Clone)]
struct SearchQuery {
    query: String,
    offset: usize,
    filtered: bool,
}

#[derive(Deserialize)]
struct SearchResponse {
    request: SearchQuery,
    page: Option<Page>,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Snapshot {
    patterns: Option<String>,
    enabled: bool,
    response: Option<SearchResponse>,
}

#[derive(Serialize)]
#[serde(tag = "type", content = "value")]
enum PickerCommand {
    SearchQuery(SearchQuery),
    ChooseCommand(u64),
    FilterCommand(bool),
}

crate::instrument_view!(FootprintPickerView, Snapshot, PickerCommand, render);

fn render(view: &Snapshot, send: Callback<PickerCommand>) -> Element {
    let mut query = use_signal(String::new);
    let mut offset = use_signal(|| 0);
    let patterns = view.patterns.as_deref().unwrap_or_default().trim();
    let restricted =
        !patterns.is_empty() && patterns != "~" && !patterns.split_whitespace().any(|s| s == "*");
    let request = SearchQuery {
        query: query(),
        offset: offset(),
        filtered: restricted && view.enabled,
    };
    use_effect(use_reactive((&request,), move |(search,)| {
        send.call(PickerCommand::SearchQuery(search));
    }));
    let response = view
        .response
        .as_ref()
        .filter(|response| response.request == request);
    rsx! {
        if restricted {
            div {class:"pad-filter",
                label {
                    input {
                        r#type:"checkbox",
                        checked:request.filtered,
                        onchange:move |event| {
                            offset.set(0);
                            send.call(PickerCommand::FilterCommand(event.checked()));
                        },
                    }
                    "Use symbol filters"
                }
                if request.filtered {small {"{patterns}"}}
            }
        }
        input {
            r#type:"search",
            aria_label:"Search footprints",
            placeholder:"Search loaded footprints",
            maxlength:"200",
            value:"{request.query}",
            oninput:move |event|{
                offset.set(0);
                query.set(event.value());
            },
            onkeydown:move |event|if event.key()==Key::Enter {event.prevent_default();},
        }
        if let Some(error)=response.and_then(|r|r.error.as_ref()) {div {role:"alert","{error}"}}
        else if let Some(page)=response.and_then(|r|r.page.as_ref()) {
            {results(page,&request,offset,send)}
        }
        else {small {"Searching…"}}
    }
}

fn results(
    page: &Page,
    request: &SearchQuery,
    mut offset: Signal<usize>,
    send: Callback<PickerCommand>,
) -> Element {
    let start = request.offset;
    let end = start + page.rows.len();
    rsx! {
        if page.total==0 {
            p {
                if request.filtered {"No loaded footprints match. Clear the search or turn off symbol filters."}
                else if !request.query.is_empty() {"No matching footprints."}
                else {"Open a .pretty folder or a .kicad_mod, .mod or .fpl file, then select this symbol again."}
            }
        } else {
            div {class:"pad-options",
                for row in &page.rows {
                    {
                        let id = row.id;
                        rsx!{
                            button {
                                key:"{id}",
                                r#type:"button",
                                disabled:row.unavailable,
                                onclick:move |_|send.call(PickerCommand::ChooseCommand(id)),
                                "{row.library}:{row.name}"
                                if let Some(record)=row.record {" · #{record}"}
                            }
                        }
                    }
                }
            }
            if page.total>100 {
                div {class:"parts-actions",
                    button {
                        r#type:"button",
                        disabled:start==0,
                        onclick:move |_|offset.set(start.saturating_sub(100)),
                        "Previous footprints"
                    }
                    span {"{start+1}–{end} of {page.total}"}
                    button {
                        r#type:"button",
                        disabled:start+100>=page.total,
                        onclick:move |_|offset.set(start+100),
                        "Next footprints"
                    }
                }
            }
        }
    }
}
