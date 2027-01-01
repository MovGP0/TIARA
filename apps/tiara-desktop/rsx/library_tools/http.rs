use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Profile {
    origin: String,
    #[serde(default)]
    description: String,
    categories_seconds: u64,
    parts_seconds: u64,
}

#[derive(Deserialize)]
struct Field {
    name: String,
    value: String,
}

#[derive(Deserialize)]
struct Entry {
    id: String,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    fields: Vec<Field>,
}

#[derive(Deserialize)]
struct Catalogue {
    category: Option<String>,
    categories: Vec<Entry>,
    parts: Vec<Entry>,
}

#[derive(Deserialize)]
struct Snapshot {
    profile: Profile,
    view: Option<Catalogue>,
    pending: bool,
    error: String,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
enum HttpCommand {
    Connect,
    Disconnect,
    Category { category: String },
    Import { category: String, part: String },
    Clear,
}

#[derive(Default)]
struct Selection {
    category: Option<String>,
    query: String,
    part: String,
}

crate::instrument_view!(HttpLibraryView, Snapshot, HttpCommand, render);

fn render(view: &Snapshot, send: Callback<HttpCommand>) -> Element {
    let selection = use_signal(Selection::default);
    let profile = &view.profile;
    rsx! {
        fieldset {
            class:"http-library",
            disabled:view.pending,
            legend {"KiCad HTTP library · REST v1"}
            if let Some(catalogue)=&view.view {
                div {class:"parts-actions",
                    span {"Connected to " strong {"{profile.origin}"}}
                    button {
                        r#type:"button",
                        onclick:move |_|send.call(HttpCommand::Disconnect),
                        "Disconnect"
                    }
                }
                {groups(catalogue,selection,send)}
            } else {
                if !profile.description.is_empty() {p {"{profile.description}"}}
                strong {"{profile.origin}"}
                small {"Category cache {profile.categories_seconds} s · Part list cache {profile.parts_seconds} s"}
                p {"This profile is offline. Confirm the server address to connect using the token in this profile. Access lasts until you disconnect or quit TIARA."}
                button {
                    r#type:"button",
                    class:"primary",
                    onclick:move |_|send.call(HttpCommand::Connect),
                    "Connect to library…"
                }
            }
            if view.pending {p {role:"status","Loading…"}}
            if !view.error.is_empty() {p {role:"alert","{view.error}"}}
        }
    }
}

fn groups(
    catalogue: &Catalogue,
    mut selection: Signal<Selection>,
    send: Callback<HttpCommand>,
) -> Element {
    let state = selection.read();
    let category = state
        .category
        .as_ref()
        .or(catalogue.category.as_ref())
        .or_else(|| catalogue.categories.first().map(|c| &c.id));
    let Some(group) = catalogue
        .categories
        .iter()
        .find(|c| Some(&c.id) == category)
    else {
        return rsx! {p {"No categories available."}};
    };
    let id = group.id.clone();
    rsx! {
        div {class:"http-choice",
            label {
                "Category"
                select {
                    value:"{group.id}",
                    onchange:move |event| {
                        selection.set(Selection{category:Some(event.value()),..Selection::default()});
                        send.call(HttpCommand::Clear);
                    },
                    for entry in &catalogue.categories {
                        option {
                            key:"{entry.id}",
                            value:"{entry.id}",
                            selected:entry.id==group.id,
                            "{entry.name}"
                        }
                    }
                }
            }
            button {
                r#type:"button",
                onclick:move |_|send.call(HttpCommand::Category{category:id.clone()}),
                "Browse parts"
            }
        }
        if !group.description.is_empty() {small {"{group.description}"}}
        if catalogue.category.as_ref()==category {{parts(&catalogue.parts,&group.id,selection,send)}}
    }
}

fn parts(
    entries: &[Entry],
    category: &str,
    mut selection: Signal<Selection>,
    send: Callback<HttpCommand>,
) -> Element {
    let state = selection.read();
    let query = state.query.to_lowercase();
    let terms = query.split_whitespace().collect::<Vec<_>>();
    let matches = entries
        .iter()
        .filter(|part| {
            let text = [&part.name, &part.id, &part.description]
                .into_iter()
                .chain(part.fields.iter().map(|field| &field.value))
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join("\n")
                .to_lowercase();
            terms.iter().all(|term| text.contains(term))
        })
        .collect::<Vec<_>>();
    let visible = &matches[..matches.len().min(200)];
    let selected = visible
        .iter()
        .find(|p| p.id == state.part)
        .or_else(|| visible.first());
    rsx! {
        input {
            r#type:"search",
            aria_label:"Filter HTTP parts",
            placeholder:"Filter by part, ID or property",
            value:"{state.query}",
            oninput:move |event|selection.write().query = event.value(),
        }
        if matches.len()>visible.len() {small {"First 200 of {matches.len()} matches. Refine the filter to see more."}}
        if let Some(part)=selected {
            {
                let category = category.to_owned();
                let id = part.id.clone();
                rsx!{
                    div {class:"http-choice",
                        label {
                            "Part"
                            select {
                                value:"{part.id}",
                                onchange:move |event|selection.write().part = event.value(),
                                for entry in visible {
                                    option {
                                        key:"{entry.id}",
                                        value:"{entry.id}",
                                        selected:entry.id==part.id,
                                        "{entry.name}"
                                        if entry.name!=entry.id {" · {entry.id}"}
                                    }
                                }
                            }
                        }
                        button {
                            r#type:"button",
                            class:"primary",
                            onclick:move |_|send.call(HttpCommand::Import{category:category.clone(),part:id.clone()}),
                            "Import part"
                        }
                    }
                    if !part.description.is_empty() {p {"{part.description}"}}
                    dl {
                        for field in &part.fields {
                            div {dt {"{field.name}"} dd {"{field.value}"}}
                        }
                    }
                    small {"Load the referenced symbol library before importing."}
                }
            }
        } else {p {"No matching parts."}}
    }
}
