use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SheetControls {
    active: Option<String>,
    editable: bool,
    shape_error: Option<String>,
    warning: Option<String>,
    shifted: Vec<String>,
    label_miss: bool,
    icon: Option<String>,
    scale: f64,
}

#[derive(Clone, Copy, Serialize)]
enum ViewCommand {
    ShowAll,
    ZoomOut,
    ZoomIn,
    Reset,
    Fit,
}

crate::instrument_view!(SchematicControls, SheetControls, ViewCommand, render);

fn render(view: &SheetControls, send: Callback<ViewCommand>) -> Element {
    let percentage = js_sys::Math::round(view.scale * 100.0);
    rsx! {
        if let Some(name)=&view.active {
            div {
                class:"group-scope",
                "aria-label":"Active group",
                button {
                    r#type:"button",
                    disabled:!view.editable,
                    title:"Return to the full schematic",
                    onclick:move |_|send.call(ViewCommand::ShowAll),
                    "All"
                }
                span { "aria-hidden":"true", "/" }
                strong { "{name}" }
            }
        }
        for error in view.shape_error.iter().chain(&view.warning).filter(|s|!s.is_empty()) {
            div { role:"alert", class:"shape-warning", "{error}" }
        }
        if !view.shifted.is_empty(){
            div {
                role:"status",
                class:"shape-warning",
                "Auto Wire will move "
                {view.shifted.join(", ")}
                ". Press Esc to cancel."
            }
        }
        if view.label_miss {
            div {
                role:"alert",
                class:"shape-warning",
                "Click an unlocked component pin or a single wire. Buses cannot take net labels."
            }
        }
        if let Some(icon)=&view.icon {
            div {
                class:"canvas-hint",
                img {class:"hint-mark",src:"{icon}",alt:""}
                h2 {"A clear space for your next circuit"}
                p { "Choose a component, then click the grid." br {} "Or open the voltage divider from the File menu." }
            }
        }
        if view.active.is_none() {
            div {class:"canvas-label","SCHEMATIC " span {"1"}}
        }
        div {
            class:"zoom-controls",
            "aria-label":"View controls",
            button {
                title:"Zoom out (-)",
                "aria-label":"Zoom out",
                onclick:move |_|send.call(ViewCommand::ZoomOut),
                "−"
            }
            button {
                title:"Reset zoom",
                onclick:move |_|send.call(ViewCommand::Reset),
                "{percentage}%"
            }
            button {
                title:"Zoom in (+)",
                "aria-label":"Zoom in",
                onclick:move |_|send.call(ViewCommand::ZoomIn),
                "+"
            }
            span { class:"separator" }
            button {
                title:"Fit circuit (Home)",
                onclick:move |_|send.call(ViewCommand::Fit),
                "Fit"
            }
        }
    }
}
