use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use wasm_bindgen::JsCast;
use web_sys::{HtmlDialogElement, HtmlElement};

fn focus_first(dialog: &HtmlDialogElement) {
    for selector in ["input, select", "button"] {
        if let Ok(Some(element)) = dialog.query_selector(selector)
            && let Some(control) = element.dyn_ref::<HtmlElement>()
        {
            let _ = control.focus();
            return;
        }
    }
}

fn keyboard(event: &KeyboardEvent) {
    event.stop_propagation();
    let raw = event.as_web_event();
    let key = raw.key();
    if key == "F5"
        || ((raw.ctrl_key() || raw.meta_key())
            && matches!(key.to_lowercase().as_str(), "n" | "o" | "s"))
    {
        event.prevent_default();
        return;
    }
    if key != "Tab" {
        return;
    }
    let Some(target) = raw
        .target()
        .and_then(|node| node.dyn_into::<web_sys::Element>().ok())
    else {
        return;
    };
    let Ok(Some(dialog)) = target.closest("dialog") else {
        return;
    };
    let Ok(nodes) = dialog.query_selector_all("button:enabled,input:enabled,select:enabled") else {
        return;
    };
    let from = if raw.shift_key() {
        0
    } else {
        nodes.length().saturating_sub(1)
    };
    let to = if raw.shift_key() {
        nodes.length().saturating_sub(1)
    } else {
        0
    };
    if nodes
        .item(from)
        .as_ref()
        .is_some_and(|node| target.is_same_node(Some(node)))
        || nodes.length() == 0
        || target == dialog
    {
        event.prevent_default();
        if let Some(node) = nodes
            .item(to)
            .and_then(|el| el.dyn_into::<HtmlElement>().ok())
        {
            let _ = node.focus();
        }
    }
}

#[component]
pub(super) fn Confirmation(
    class: &'static str,
    title: &'static str,
    submit: &'static str,
    busy: bool,
    disabled: bool,
    error: String,
    onchoice: Callback<bool>,
    children: Element,
) -> Element {
    let mut mounted = use_signal(|| None::<HtmlDialogElement>);
    use_drop(move || {
        if let Some(dialog) = mounted.peek().as_ref() {
            dialog.close();
        }
    });
    rsx! {
        dialog {
            class: "workbench-dialog {class}",
            tabindex: "-1",
            "aria-label": title,
            "aria-modal": "true",
            "aria-busy": "{busy}",
            onmounted: move |event| {
                let Ok(element) = event.as_web_event().dyn_into::<HtmlDialogElement>() else {return};
                if element.show_modal().is_ok() { focus_first(&element); }
                mounted.set(Some(element));
            },
            oncancel: move |event| {
                event.prevent_default();
                if !busy { onchoice.call(false); }
            },
            onkeydown: move |event| {
                keyboard(&event);
                if event.key() == Key::Escape {
                    event.prevent_default();
                    if !busy { onchoice.call(false); }
                }
            },
            form {
                onsubmit: move |event| {
                    event.prevent_default();
                    if !busy && !disabled { onchoice.call(true); }
                },
                header {
                    h2 { "{title}" }
                    button {
                        r#type: "button",
                        "aria-label": "Close {title}",
                        disabled: busy,
                        onclick: move |_| onchoice.call(false),
                        "×"
                    }
                }
                fieldset {
                    class: "dialog-fields",
                    disabled: busy,
                    {children}
                }
                if !error.is_empty() {
                    p { class: "dialog-error", role: "alert", "{error}" }
                }
                footer {
                    span { class: "toolbar-spacer" }
                    button {
                        r#type: "button",
                        disabled: busy,
                        onclick: move |_| onchoice.call(false),
                        "Cancel"
                    }
                    button {
                        r#type: "submit",
                        class: "primary",
                        disabled: busy || disabled,
                        if busy { "Running…" } else { "{submit}" }
                    }
                }
            }
        }
    }
}
