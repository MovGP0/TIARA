//! Schematic groups and saved template tools.
mod dialog;
mod groups;
mod scope;
mod templates;

use dioxus::prelude::*;
use serde::Deserialize;

type Id = u64;

#[derive(Deserialize)]
struct Identity {
    id: Id,
}

fn icon(data: &str) -> Element {
    rsx! {
        svg {
            class: "icon",
            view_box: "0 0 24 24",
            "aria-hidden": "true",
            fill: "none",
            stroke: "currentColor",
            stroke_width: "1.65",
            stroke_linecap: "round",
            stroke_linejoin: "round",
            path { d: "{data}" }
        }
    }
}
