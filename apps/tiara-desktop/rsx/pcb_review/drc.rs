use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

#[derive(Deserialize)]
struct Snapshot {
    issues: Vec<Issue>,
    index: usize,
    unplaced: Option<String>,
}

#[derive(Deserialize)]
struct Issue {
    kind: Category,
    message: String,
    layer: Option<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Category {
    Placement,
    Edge,
    Width,
    Dangling,
    Collision,
    Clearance,
    Unrouted,
    Incomplete,
}

impl Category {
    const fn label(self) -> &'static str {
        match self {
            Self::Placement => "Placement",
            Self::Edge => "Board edge",
            Self::Width => "Track width",
            Self::Dangling => "Open end",
            Self::Collision => "Collision",
            Self::Clearance => "Clearance",
            Self::Unrouted => "Unrouted",
            Self::Incomplete => "Incomplete",
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "lowercase")]
enum ReviewCommand {
    Select(usize),
    Finish,
}

crate::instrument_view!(DrcResults, Snapshot, ReviewCommand, render);

fn step(event: &KeyboardEvent, current: usize, count: usize, send: Callback<ReviewCommand>) {
    let next = match event.key() {
        Key::ArrowUp => current.saturating_sub(1),
        Key::ArrowDown => current.saturating_add(1),
        _ => return,
    }
    .min(count.saturating_sub(1));
    event.prevent_default();
    if let Some(target) = event
        .as_web_event()
        .target()
        .and_then(|el| el.dyn_into::<web_sys::Element>().ok())
        .and_then(|el| el.closest(".pcb-drc-list").ok().flatten())
        .and_then(|list| {
            list.query_selector(&format!("button:nth-child({})", next + 1))
                .ok()
                .flatten()
        })
        .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
    {
        let _ = target.focus();
    }
    send.call(ReviewCommand::Select(next));
}

fn render(snapshot: &Snapshot, send: Callback<ReviewCommand>) -> Element {
    let count = snapshot.issues.len();
    let current = snapshot.index;
    let initial = if current < count { current } else { 0 };
    rsx! {
        section {
            class: "pcb-inspector pcb-drc",
            aria_label: "DRC results",
            div {
                h3 { "Design rule check " span { "F7" } }
                strong {
                    if count == 0 { "No problems found" }
                    else if count == 1 { "1 result" }
                    else { "{count} results" }
                }
                small { "Checks pad placement, copper clearance, track width and connections." }
                if count > 0 {
                    small { "Select a result to inspect it. Use ↑ and ↓ to step through the list." }
                }
            }
            div {
                class: "pcb-drc-list",
                onkeydown: move |event| step(&event, current, count, send),
                for (index, item) in snapshot.issues.iter().enumerate() {
                    button {
                        aria_pressed: "{current == index}",
                        onclick: move |_| send.call(ReviewCommand::Select(index)),
                        onmounted: move |event| async move {
                            if initial == index {
                                let _ = event.set_focus(true).await;
                            }
                        },
                        strong { "{item.kind.label()}" }
                        if let Some(layer) = &item.layer {
                            span { if layer == "front" { "Front" } else { "Back" } }
                        }
                        div { "{item.message}" }
                    }
                }
            }
            div {
                if let Some(name) = snapshot.unplaced.as_deref().filter(|s| !s.is_empty()) {
                    small { "{name} has no board position. Return to the editor and choose Place." }
                }
                button {
                    onmounted: move |event| async move {
                        if count == 0 {
                            let _ = event.set_focus(true).await;
                        }
                    },
                    onclick: move |_| send.call(ReviewCommand::Finish),
                    "Return to editing"
                }
            }
        }
    }
}
