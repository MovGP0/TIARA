use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::Deserialize;
use wasm_bindgen::JsCast;

crate::instrument_view!(TerminalSplit, Split, f64, render);

#[derive(Deserialize)]
struct Split {
    height: f64,
    expanded: bool,
}

fn divider(event: &PointerEvent) -> Option<web_sys::Element> {
    event.as_web_event().target()?.dyn_into().ok()
}

fn render(view: &Split, send: Callback<f64>) -> Element {
    let height = view.height;
    let resize = move |value: f64| send.call(value.round().clamp(15.0, 75.0));
    rsx! {
        if view.expanded {
            div {
                role: "separator",
                class: "py-divider",
                aria_label: "Resize terminal",
                tabindex: "0",
                aria_orientation: "horizontal",
                aria_valuenow: "{height}",
                aria_valuemin: "15",
                aria_valuemax: "75",
                aria_valuetext: "{height}%",
                onpointerdown: move |event: PointerEvent| {
                    let pointer = event.as_web_event();
                    if pointer.button() == 0 && let Some(element) = divider(&event) {
                        event.prevent_default();
                        let _ = element.set_pointer_capture(pointer.pointer_id());
                    }
                },
                onpointermove: move |event: PointerEvent| {
                    let pointer = event.as_web_event();
                    if let Some(element) = divider(&event)
                        && element.has_pointer_capture(pointer.pointer_id())
                        && let Ok(Some(panel)) = element.closest(".rsx-root")
                        && let Some(parent) = panel.parent_element() {
                        let rect = parent.get_bounding_client_rect();
                        if rect.height() > 0.0 {
                            resize((rect.bottom() - f64::from(pointer.client_y())) * 100.0 / rect.height());
                        }
                    }
                },
                onkeydown: move |event| {
                    let delta = match event.key() {
                        Key::ArrowUp => 5.0,
                        Key::ArrowDown => -5.0,
                        _ => return,
                    };
                    event.prevent_default();
                    resize(height + delta);
                },
            }
        }
        section {
            class: "py-panel",
            aria_label: "Terminal panel",
            height: if view.expanded { format!("{height}%") } else { "auto".to_owned() },
            div { "data-rsx-slot": "terminal" }
        }
    }
}
