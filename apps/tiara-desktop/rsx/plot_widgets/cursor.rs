use super::Point;
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Marker {
    name: String,
    class_name: Option<String>,
    x: f64,
    top: f64,
    bottom: f64,
    removable: bool,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum CursorCommand {
    Erase,
    Menu { point: Option<Point> },
}

crate::instrument_view!(CursorMarker, Marker, CursorCommand, marker);

fn marker(view: &Marker, send: Callback<CursorCommand>) -> Element {
    let removable = view.removable;
    rsx! {
        g {
            class: view.class_name.as_deref(),
            "data-result-cursor": "{view.name}",
            "role": removable.then_some("group"),
            "aria-label": removable.then(|| format!("Cursor {} marker", view.name)),
            "tabindex": removable.then_some("0"),
            "aria-keyshortcuts": removable.then_some("Delete Shift+F10"),
            oncontextmenu: move |event| {
                if removable {
                    let native = event.as_web_event();
                    event.prevent_default();
                    event.stop_propagation();
                    native.stop_propagation();
                    let point = [f64::from(native.client_x()), f64::from(native.client_y())];
                    send.call(CursorCommand::Menu { point: Some(point) });
                }
            },
            onkeydown: move |event| {
                if !removable {
                    return;
                }
                let native = event.as_web_event();
                let command = match event.key() {
                    Key::Delete => CursorCommand::Erase,
                    Key::ContextMenu => CursorCommand::Menu { point: None },
                    Key::F10 if native.shift_key() => CursorCommand::Menu { point: None },
                    _ => return,
                };
                event.prevent_default();
                event.stop_propagation();
                native.stop_propagation();
                send.call(command);
            },
            g { "data-rsx-slot": "children" }
            if removable {
                rect {
                    x: view.x - 6.0,
                    y: view.top,
                    width: "12",
                    height: view.bottom - view.top,
                    fill: "transparent",
                    stroke: "none",
                    "cursor": "context-menu",
                }
            }
        }
    }
}
