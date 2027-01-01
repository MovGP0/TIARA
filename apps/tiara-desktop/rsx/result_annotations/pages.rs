use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

crate::instrument_view!(ResultPageTabs, Tabs, Action, tabs);
crate::instrument_view!(ResultPageDialog, Dialog, Edit, dialog);

#[derive(Deserialize)]
struct Page {
    id: String,
    name: String,
    title: String,
    summary: String,
}

#[derive(Deserialize)]
struct Tabs {
    pages: Vec<Page>,
    active: Option<String>,
    busy: bool,
}

#[derive(Serialize)]
enum Action {
    ActivateCommand(String),
}

fn activate(index: usize, model: Signal<Tabs>, send: Callback<Action>) {
    if let Some(page) = model.peek().pages.get(index) {
        send.call(Action::ActivateCommand(page.id.clone()));
    }
}

fn tabs(model: &Tabs, send: Callback<Action>) -> Element {
    let snapshot = use_context::<Signal<Tabs>>();
    let count = model.pages.len();
    let mut list = use_signal(|| None::<web_sys::Element>);
    let mut previous = use_signal(|| model.active.clone());
    use_effect(move || {
        let view = snapshot.read();
        if view.busy {
            return;
        }
        let mounted = list.read();
        let Some(node) = mounted.as_ref() else {
            return;
        };
        let restore = *previous.peek() != view.active
            || node
                .closest("dialog[open]:not(:focus-within)")
                .ok()
                .flatten()
                .is_some();
        previous.set(view.active.clone());
        // The parent dialog can request focus before the web renderer has
        // committed the enabled state and selected tab.
        if restore
            && let Ok(Some(active)) = node.query_selector("[aria-selected=true]")
            && let Some(button) = active.dyn_ref::<web_sys::HtmlElement>()
        {
            let _ = button.focus();
        }
    });
    rsx! {
        div {
            class: "result-page-tabs",
            onmounted: move |event| list.set(Some(event.as_web_event())),
            role: "tablist",
            aria_label: "Result pages",
            aria_busy: "{model.busy}",
            for (index, page) in model.pages.iter().enumerate() {
                button {
                    key: "{page.id}",
                    role: "tab",
                    r#type: "button",
                    disabled: model.busy,
                    tabindex: if model.active.as_ref() == Some(&page.id) { "0" } else { "-1" },
                    aria_selected: "{model.active.as_ref() == Some(&page.id)}",
                    aria_label: if page.name.trim().is_empty() { "Unnamed result page {index + 1}" } else { "{page.name}" },
                    title: "{page.name}\n{page.title}\n{page.summary}",
                    onclick: move |_| activate(index, snapshot, send),
                    onkeydown: move |event| {
                        let next = match event.key() {
                            Key::ArrowRight => (index + 1) % count,
                            Key::ArrowLeft => (index + count - 1) % count,
                            Key::Home => 0,
                            Key::End => count - 1,
                            _ => return,
                        };
                        event.prevent_default();
                        event.stop_propagation();
                        activate(next, snapshot, send);
                    },
                    "{page.name}"
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Dialog {
    name: String,
    kind: Kind,
    submit: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Rename,
    Clear,
}

#[derive(Serialize)]
enum Edit {
    DirtyEvent,
    SubmitCommand(String),
}

fn dialog(model: &Dialog, send: Callback<Edit>) -> Element {
    let mut name = use_signal(|| model.name.clone());
    let snapshot = use_context::<Signal<Dialog>>();
    let mut handled = use_signal(|| 0);
    use_effect(move || {
        let submit = snapshot.read().submit;
        if submit != *handled.peek() {
            handled.set(submit);
            send.call(Edit::SubmitCommand(name.peek().clone()));
        }
    });
    rsx! {
        if matches!(model.kind, Kind::Rename) {
            label { class: "dialog-field", "Page name"
                input {
                    value: "{name}",
                    onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                    oninput: move |event| {
                        name.set(event.value());
                        send.call(Edit::DirtyEvent);
                    },
                }
            }
        } else {
            p { "Save the result pages before clearing them?" }
            button {
                r#type: "button",
                disabled: true,
                title: "Save before clearing requires saving the complete results document.",
                "Save..."
            }
            p { "Discard removes all result pages. Cancel keeps them." }
        }
    }
}
