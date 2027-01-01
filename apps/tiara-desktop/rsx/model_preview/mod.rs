//! Model and assembly previews share an orbit camera. WebGL resources stay in the browser.
mod assembly;
mod viewport;

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Preview {
    index: usize,
    visible: Option<bool>,
    loading: bool,
    error: String,
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum PreviewCommand {
    Load,
    Close,
}

crate::instrument_view!(ModelPreview, Preview, PreviewCommand, preview);

fn preview(view: &Preview, send: Callback<PreviewCommand>) -> Element {
    let mut reveal = use_signal(|| false);
    let open = view.visible.is_some() && view.error.is_empty();
    let action = if open {
        "Close preview"
    } else {
        "Preview 3D model"
    };
    rsx! {
        button {
            r#type: "button",
            aria_label: "{action} {view.index + 1}",
            aria_expanded: open,
            disabled: view.loading,
            onclick: move |_| {
                reveal.set(false);
                send.call(if open { PreviewCommand::Close } else { PreviewCommand::Load });
            },
            if view.loading { "Loading…" } else { "{action}" }
        }
        if !view.error.is_empty() {
            p { role: "alert", "{view.error}" }
        }
        if open {
            if view.visible == Some(true) || reveal() {
                div { "data-rsx-slot": "viewport" }
            } else {
                p {
                    "Hidden in footprint. "
                    button {
                        r#type: "button",
                        onclick: move |_| reveal.set(true),
                        "Show hidden model"
                    }
                }
            }
        }
    }
}
