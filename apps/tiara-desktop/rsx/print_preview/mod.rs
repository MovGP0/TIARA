//! The print stylesheet requires the SVG paper to remain a direct child of the
//! native dialog. Mount controls on either side of the measured drawing.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
mod measurement;
mod session;
mod sheet;

crate::instrument_view!(PrintPreviewHeader, Header, PreviewCommand, header);
crate::instrument_view!(PrintPreviewFooter, Footer, PreviewCommand, footer);

#[derive(Deserialize)]
struct Header {
    title: String,
    name: String,
    paper: String,
    orientation: String,
    busy: bool,
}

#[derive(Deserialize)]
struct Footer {
    busy: bool,
    ready: bool,
    status: String,
    error: String,
}

#[derive(Serialize)]
#[serde(tag = "action", rename_all = "camelCase")]
enum PreviewCommand {
    Close,
    Print,
}

fn header(view: &Header, send: Callback<PreviewCommand>) -> Element {
    let orientation = view.orientation.to_lowercase();
    rsx! {
        header {
            h2 { id: "{view.title}", "Print Preview" }
            button {
                r#type: "button",
                aria_label: "Close Print Preview",
                disabled: view.busy,
                onclick: move |_| send.call(PreviewCommand::Close),
                "×"
            }
        }
        p {
            class: "print-preview-caption",
            "{view.name} · {view.paper} {orientation}"
        }
    }
}

fn focus_close(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}

fn footer(view: &Footer, send: Callback<PreviewCommand>) -> Element {
    rsx! {
        if !view.ready && view.error.is_empty() {
            p {
                class: "print-preview-caption",
                role: "status",
                "Preparing page and font measurements…"
            }
        }
        if !view.error.is_empty() {
            p {
                class: "dialog-error",
                role: "alert",
                "{view.error}"
            }
        }
        if !view.status.is_empty() {
            p {
                class: "print-preview-caption",
                role: "status",
                "{view.status}"
            }
        }
        footer {
            button {
                r#type: "button",
                disabled: view.busy || !view.ready,
                onclick: move |_| send.call(PreviewCommand::Print),
                "Print..."
            }
            span { class: "toolbar-spacer" }
            button {
                r#type: "button",
                "data-print-close": "true",
                disabled: view.busy,
                onmounted: focus_close,
                onclick: move |_| send.call(PreviewCommand::Close),
                "Close"
            }
        }
    }
}
