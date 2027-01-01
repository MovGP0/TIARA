mod drawing;
mod overlay;
mod page;
mod picture;
mod title;

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}

// The enclosing native dialog owns its form and keyboard submission. Handle
// each request exactly once, reading the latest field values at that point.
fn use_submit(sequence: usize, mut submit: impl FnMut() + 'static) {
    let mut handled = use_signal(|| 0);
    use_effect(use_reactive((&sequence,), move |(number,)| {
        if *handled.peek() != number {
            handled.set(number);
            submit();
        }
    }));
}

#[derive(Deserialize)]
struct Marker {
    text: String,
    sequence: usize,
}

#[derive(Serialize)]
enum MarkerCommand {
    Clear,
    Submit(String),
}

crate::instrument_view!(MarkerLabelDialog, Marker, MarkerCommand, marker);

fn marker(view: &Marker, send: Callback<MarkerCommand>) -> Element {
    let mut label = use_signal(|| view.text.clone());
    use_submit(view.sequence, move || {
        send.call(MarkerCommand::Submit(label.peek().clone()));
    });
    rsx! {
        label {
            class: "dialog-field",
            "Label"
            input {
                value: "{label}",
                onmounted: focus,
                oninput: move |event| {
                    label.set(event.value());
                    send.call(MarkerCommand::Clear);
                }
            }
        }
    }
}

#[derive(Serialize)]
enum ToastCommand {
    Dismiss,
}

#[derive(Deserialize)]
struct Toast {
    message: String,
}

crate::instrument_view!(PlacementToast, Toast, ToastCommand, toast);

fn toast(view: &Toast, send: Callback<ToastCommand>) -> Element {
    rsx! {
        div {
            class: "placement-toast",
            role: "alert",
            span {
                "aria-hidden": "true",
                class: "placement-toast-mark",
                "!"
            }
            span { "{view.message}" }
            button {
                r#type: "button",
                "aria-label": "Dismiss collision warning",
                onclick: move |_| send.call(ToastCommand::Dismiss),
                span { "data-rsx-slot": "close" }
            }
        }
    }
}

#[derive(Deserialize)]
struct Bounds {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    anchor: [f64; 2],
    screen: [f64; 2],
    zoom: f64,
}

#[derive(Deserialize)]
struct Popup {
    id: String,
    bounds: Option<Bounds>,
}

#[derive(Serialize)]
enum PopupCommand {}

crate::instrument_view!(AnnotationPopup, Popup, PopupCommand, popup);

fn popup(view: &Popup, _: Callback<PopupCommand>) -> Element {
    let (style, viewport, width, height) = view.bounds.as_ref().map_or_else(
        || ("visibility:hidden".to_owned(), String::new(), 1.0, 1.0),
        |bounds| {
            let width = bounds.width.max(1.0);
            let height = bounds.height.max(1.0);
            let [screen_width, screen_height] = bounds.screen;
            let scale = bounds
                .zoom
                .abs()
                .min((screen_width - 32.0).max(1.0) / width)
                .min((screen_height - 32.0).max(1.0) / height);
            let left = (bounds.anchor[0] + 16.0)
                .min((-width).mul_add(scale, screen_width) - 24.0)
                .max(6.0);
            let top = bounds.anchor[1]
                .min((-height).mul_add(scale, screen_height) - 24.0)
                .max(6.0);
            (
                format!("visibility:visible;left:{left}px;top:{top}px"),
                format!("{} {} {width} {height}", bounds.x, bounds.y),
                width * scale,
                height * scale,
            )
        },
    );
    rsx! {
        div {
            role: "tooltip",
            id: "{view.id}",
            class: "annotation-popup",
            style,
            svg {
                view_box: viewport,
                width: "{width}",
                height: "{height}",
                g { "data-rsx-slot": "content" }
            }
        }
    }
}
