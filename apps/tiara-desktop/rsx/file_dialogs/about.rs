use super::focus;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(AboutInformation, Snapshot, AboutCommand, render);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    title: String,
    info: Option<Application>,
    date: Option<String>,
    database_license: String,
    error: String,
    opening_link: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Application {
    name: String,
    version: String,
    operating_system: String,
    architecture: String,
    license: String,
    copyright: Option<String>,
    repository: String,
    license_text: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum AboutCommand {
    Close,
    Repository,
}

fn render(view: &Snapshot, send: Callback<AboutCommand>) -> Element {
    let date = view.date.as_deref().unwrap_or_default();
    rsx! {
        header {
            h2 { id: "{view.title}", "About TIARA" }
            button {
                r#type: "button",
                aria_label: "Close About TIARA",
                onclick: move |_| send.call(AboutCommand::Close),
                "×"
            }
        }
        section {
            class: "about-information",
            aria_label: "Application information",
            if let Some(info) = &view.info {
                h3 { "{info.name}" }
                p { "Electronic circuit workbench" }
                dl {
                    dt { "Version" }
                    dd { "{info.version}" }
                    dt { "Build date" }
                    dd { "{date}" }
                    dt { "Platform" }
                    dd { "{info.operating_system} · {info.architecture}" }
                    dt { "License" }
                    dd { "{info.license}" }
                }
                if let Some(copyright) = info.copyright.as_ref().filter(|s| !s.is_empty()) {
                    p { "{copyright}" }
                }
                p { class: "about-repository", "{info.repository}" }
                button {
                    r#type: "button",
                    disabled: view.opening_link,
                    title: "{info.repository}",
                    onclick: move |_| send.call(AboutCommand::Repository),
                    "Open source repository"
                }
                details {
                    summary { tabindex: "0", "License text" }
                    pre { "{info.license_text}" }
                }
                details {
                    summary { tabindex: "0", "SurrealDB license" }
                    pre { "{view.database_license}" }
                }
            } else if view.error.is_empty() {
                p { role: "status", "Loading application information…" }
            }
            if !view.error.is_empty() {
                p {
                    class: "dialog-error",
                    role: "alert",
                    "{view.error}"
                }
            }
        }
        footer {
            span { class: "toolbar-spacer" }
            button {
                "data-about-ok": "true",
                r#type: "submit",
                class: "primary",
                onmounted: focus,
                "OK"
            }
        }
    }
}
