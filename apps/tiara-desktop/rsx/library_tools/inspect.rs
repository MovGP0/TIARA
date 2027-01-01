use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Summary {
    format: String,
    bytes: String,
    counts: Vec<(String, String)>,
}

#[derive(Deserialize)]
#[serde(tag = "status", rename_all = "lowercase")]
enum State {
    Idle,
    Loading,
    Error { message: String },
    Ready { summary: Summary },
}

#[derive(Deserialize)]
struct Snapshot {
    index: usize,
    path: String,
    state: State,
}

#[derive(Serialize)]
enum InspectCommand {
    Inspect,
}

crate::instrument_view!(InspectModelView, Snapshot, InspectCommand, render);

fn render(view: &Snapshot, send: Callback<InspectCommand>) -> Element {
    let loading = matches!(view.state, State::Loading);
    let preview = view
        .path
        .rsplit_once('.')
        .is_some_and(|(_, ext)| super::model_extension(&ext.to_ascii_lowercase()));
    rsx! {
        div {class:"model-inspection",
            button {
                r#type:"button",
                aria_label:"Inspect 3D model {view.index+1}",
                disabled:loading,
                onclick:move |_|send.call(InspectCommand::Inspect),
                if loading {"Inspecting…"}
                else if matches!(view.state,State::Ready{..}) {"Inspect again"}
                else {"Inspect 3D model"}
            }
            if preview {div {"data-rsx-slot":"preview"}}
            if let State::Error{message}=&view.state {p {role:"alert","{message}"}}
            if let State::Ready{summary}=&view.state {
                div {role:"status",
                    strong {"{summary.format}"} " · {summary.bytes} bytes"
                    dl {
                        for (label,count) in &summary.counts {
                            div {dt {"{label}"} dd {"{count}"}}
                        }
                    }
                    small {"File structure only. Geometry and fit are unverified. External references stay unopened."}
                }
            }
        }
    }
}
