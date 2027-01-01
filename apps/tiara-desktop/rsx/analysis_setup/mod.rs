mod mode;
mod spectrum;

use dioxus::prelude::*;

struct Form<'a> {
    title: &'static str,
    submit_label: &'static str,
    busy: bool,
    unavailable: bool,
    error: &'a str,
    help_available: bool,
}

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}

fn form<C: Clone + 'static>(
    state: &Form<'_>,
    contents: Element,
    actions: Element,
    send: Callback<C>,
    cancel: impl Fn() -> C + Clone + 'static,
    help: Option<C>,
    submit: impl Fn() -> C + 'static,
) -> Element {
    let busy = state.busy;
    let disabled = busy || state.unavailable;
    let close = cancel.clone();
    rsx! {
        form {
            onsubmit: move |event| {
                event.prevent_default();
                if !disabled {
                    send.call(submit());
                }
            },
            header {
                h2 { "{state.title}" }
                button {
                    r#type: "button",
                    "aria-label": "Close {state.title}",
                    disabled: busy,
                    onclick: move |_| send.call(close()),
                    "×"
                }
            }
            fieldset {
                class: "dialog-fields",
                disabled: busy,
                {contents}
            }
            if !state.error.is_empty() {
                p { class: "dialog-error", role: "alert", "{state.error}" }
            }
            footer {
                if let Some(command) = help {
                    button {
                        r#type: "button",
                        "data-action": "help",
                        disabled: busy || !state.help_available,
                        title: if state.help_available { "Open the TIARA wiki (F1)" } else { "Help is unavailable." },
                        onclick: move |_| send.call(command.clone()),
                        "Help"
                    }
                }
                span { class: "toolbar-spacer" }
                {actions}
                button {
                    r#type: "button",
                    "data-action": "cancel",
                    disabled: busy,
                    onclick: move |_| send.call(cancel()),
                    "Cancel"
                }
                button {
                    r#type: "submit",
                    class: "primary",
                    disabled,
                    if busy { "Running…" } else { "{state.submit_label}" }
                }
            }
        }
    }
}
