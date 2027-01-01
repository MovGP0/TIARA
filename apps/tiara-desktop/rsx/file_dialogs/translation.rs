use super::focus;
use dioxus::prelude::*;
use serde::Deserialize;

crate::instrument_view!(XmlTranslationReview, Snapshot, (), render);

#[derive(Deserialize)]
struct Snapshot {
    filename: String,
    target: String,
    changes: Vec<Change>,
}

#[derive(Deserialize)]
struct Change {
    id: String,
    before: String,
    after: String,
}

fn render(view: &Snapshot, _: Callback<()>) -> Element {
    let count = view.changes.len();
    rsx! {
        p {
            class: "translation-summary",
            if count == 1 { "One note matches" } else { "{count} notes match" }
            " by ID in "
            strong { "{view.target}" }
            "."
        }
        p {
            class: "translation-source",
            "Translation file "
            bdi { "{view.filename}" }
        }
        ol {
            aria_label: "Note changes",
            tabindex: "0",
            onmounted: focus,
            for change in &view.changes {
                li {
                    key: "{change.id}",
                    code { "{change.id}" }
                    {note("Current text", &change.before)}
                    {note("Translation", &change.after)}
                }
            }
        }
        p { "You can undo all changes in one step." }
    }
}

fn note(heading: &str, content: &str) -> Element {
    rsx! {
        div {
            h3 { "{heading}" }
            p {
                dir: "auto",
                if content.is_empty() { em { "Empty" } } else { "{content}" }
            }
        }
    }
}
