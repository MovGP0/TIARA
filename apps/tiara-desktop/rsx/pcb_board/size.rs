use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(BoardDimensions, Dimensions, SizeCommand, render);

#[derive(Deserialize)]
struct Dimensions {
    width: f64,
    height: f64,
    fields: [String; 2],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum SizeCommand {
    Width(String),
    Height(String),
    Resize,
}

fn render(view: &Dimensions, send: Callback<SizeCommand>) -> Element {
    let [width, height] = &view.fields;
    let unchanged =
        width.parse::<f64>() == Ok(view.width) && height.parse::<f64>() == Ok(view.height);
    rsx! {
        form {
            class: "pcb-row pcb-size",
            onsubmit: move |event| {
                event.prevent_default();
                send.call(SizeCommand::Resize);
            },
            label {
                "Width"
                input {
                    r#type: "number",
                    step: "any",
                    min: "1",
                    max: "2000",
                    required: true,
                    value: "{width}",
                    oninput: move |event| send.call(SizeCommand::Width(event.value())),
                }
            }
            label {
                "Height"
                input {
                    r#type: "number",
                    step: "any",
                    min: "1",
                    max: "2000",
                    required: true,
                    value: "{height}",
                    oninput: move |event| send.call(SizeCommand::Height(event.value())),
                }
            }
            button {
                disabled: unchanged,
                "Resize"
            }
        }
    }
}
