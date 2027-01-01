use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(ProteusModelPicker, Snapshot, PickerCommand, render);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum PickerCommand {
    Choose,
    Confirm,
    Discard,
    Remove,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Preview {
    file: String,
    name: String,
    line: usize,
    family: String,
    terminals: Vec<(String, String)>,
    positional: bool,
    different_library: bool,
}

#[derive(Deserialize)]
struct Snapshot {
    selected: Option<Preview>,
    pending: Option<Preview>,
    error: String,
    busy: bool,
    library: Option<String>,
}

fn render(view: &Snapshot, send: Callback<PickerCommand>) -> Element {
    rsx! {
        div {
            class:"proteus-picker",
            aria_busy:view.busy,
            div {class:"proteus-drive",
                button {
                    r#type:"button",
                    disabled:view.busy,
                    onclick:move |_|send.call(PickerCommand::Choose),
                    "Choose SPICE library…"
                }
                if let Some(selected)=&view.selected {
                    strong {"Selected · {selected.file} · line {selected.line} · {selected.name}"}
                    button {
                        r#type:"button",
                        disabled:view.busy,
                        onclick:move |_|send.call(PickerCommand::Remove),
                        "Remove selection"
                    }
                }
            }
            if !view.error.is_empty() {
                p {class:"proteus-gap",role:"alert","{view.error}"}
            }
            if let Some(pending)=&view.pending {
                div {class:"proteus-candidate",
                    strong {"{pending.file} · line {pending.line} · {pending.family} · {pending.name}"}
                    if let Some(library)=view.library.as_deref().filter(|_|pending.different_library) {
                        p {class:"proteus-gap","The project names {library}. Check that this file supplies the intended model."}
                    }
                    p {
                        if pending.positional {"Numeric terminals give positions only. Verify each role against the library."}
                        else {"Check the SPICE terminal order before confirming."}
                    }
                    ol {aria_label:"Proposed SPICE terminal order",
                        for (role,terminal) in &pending.terminals {
                            li {"{role}" if role!=terminal {" → {terminal}"}}
                        }
                    }
                    if pending.family=="NPN" && pending.terminals.len()==3 {
                        p {"This symbol has three pins. TIARA connects the transistor substrate to ground for simulation."}
                    }
                    div {class:"proteus-drive",
                        button {
                            r#type:"button",
                            disabled:view.busy,
                            onclick:move |_|send.call(PickerCommand::Confirm),
                            "Confirm model and pin order"
                        }
                        button {
                            r#type:"button",
                            disabled:view.busy,
                            onclick:move |_|send.call(PickerCommand::Discard),
                            "Discard preview"
                        }
                    }
                }
            }
        }
    }
}
