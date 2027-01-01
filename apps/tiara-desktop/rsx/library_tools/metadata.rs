use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Snapshot {
    rows: Vec<(String, String)>,
    copied: Option<bool>,
}

#[derive(Serialize)]
struct CopyCommand {
    text: String,
}

crate::instrument_view!(PartMetadataView, Snapshot, CopyCommand, render);

fn render(view: &Snapshot, send: Callback<CopyCommand>) -> Element {
    let fields = view.rows.iter().filter(|(_, value)| !value.is_empty());
    let text = fields
        .clone()
        .map(|(name, value)| format!("{name}\t{value}"))
        .collect::<Vec<_>>()
        .join("\n");
    rsx! {
        div {class:"part-metadata",
            div {
                button {
                    r#type:"button",
                    onclick:move |_|send.call(CopyCommand{text:text.clone()}),
                    "Copy metadata"
                }
                if let Some(copied)=view.copied {
                    span {role:"status",
                        if copied {"Copied"} else {"Clipboard unavailable. Select the values to copy them."}
                    }
                }
            }
            table {
                aria_label:"Component metadata",
                tbody {
                    for (name,value) in fields {
                        tr {th {scope:"row","{name}"} td {"{value}"}}
                    }
                }
            }
        }
    }
}
