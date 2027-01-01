mod frequency;
mod series;
mod transfer;
mod transient;

pub use transfer::{AcSettings, NoiseSettings, SweepSettings, ac_fields, dc_fields, noise_fields};
pub use transient::{TransientSettings, transient_fields};

use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(AcNodalDialog, Nodal, DialogCommand<String>, nodal);
crate::instrument_view!(AcTimeDialog, Status, DialogCommand<u8>, time);

#[derive(Clone, PartialEq, Deserialize)]
struct Failure {
    attempt: u32,
    message: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Status {
    title: String,
    busy: bool,
    help_available: Option<bool>,
    failure: Failure,
}

#[derive(Deserialize)]
struct Snapshot<T> {
    #[serde(flatten)]
    status: Status,
    settings: T,
}

#[derive(Clone, Serialize)]
enum DialogCommand<T> {
    Apply(T),
    Help,
    Cancel,
    Draw(String),
}

fn use_error(status: &Status) -> Signal<String> {
    let mut error = use_signal(String::new);
    use_effect(use_reactive((&status.failure,), move |(failure,)| {
        if failure.attempt != 0 {
            error.set(failure.message);
        }
    }));
    error
}

fn form<T: Clone + 'static>(
    status: &Status,
    mut error: Signal<String>,
    contents: Element,
    send: Callback<DialogCommand<T>>,
    mut apply: impl FnMut() -> Result<T, &'static str> + 'static,
    actions: Element,
    submit: Option<&str>,
) -> Element {
    let busy = status.busy;
    let disabled = busy || submit.is_none();
    let caption = submit.unwrap_or("Calculate");
    rsx! {
        form {
            onsubmit: move |event| {
                event.prevent_default();
                if !disabled {
                    match apply() {
                        Ok(value) => {
                            error.write().clear();
                            send.call(DialogCommand::Apply(value));
                        }
                        Err(message) => error.set(message.to_owned()),
                    }
                }
            },
            header {
                h2 { "{status.title}" }
                button {
                    r#type: "button",
                    "aria-label": "Close {status.title}",
                    disabled: busy,
                    onclick: move |_| send.call(DialogCommand::Cancel),
                    "×"
                }
            }
            fieldset {
                class: "dialog-fields",
                disabled: busy,
                {contents}
            }
            if !error.read().is_empty() {
                p { class: "dialog-error", role: "alert", "{error}" }
            }
            footer {
                if let Some(available) = status.help_available {
                    button {
                        r#type: "button",
                        "data-action": "help",
                        disabled: busy || !available,
                        title: if available { "Open the TIARA wiki (F1)" } else { "Help is unavailable." },
                        onclick: move |_| send.call(DialogCommand::Help),
                        "Help"
                    }
                }
                span { class: "toolbar-spacer" }
                {actions}
                button {
                    r#type: "button",
                    "data-action": "cancel",
                    disabled: busy,
                    onclick: move |_| send.call(DialogCommand::Cancel),
                    "Cancel"
                }
                button {
                    r#type: "submit",
                    class: "primary",
                    disabled,
                    if busy { "Running…" } else { "{caption}" }
                }
            }
        }
    }
}

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}

const STARTUP: [(&str, &str); 3] = [
    ("calculateOperatingPoint", "Calculate operating point"),
    ("useInitialConditions", "Use initial conditions"),
    ("zeroInitialValues", "Zero initial values"),
];

fn text_field(
    label: &str,
    value: &str,
    initial: bool,
    mut change: impl FnMut(String) + 'static,
) -> Element {
    rsx! {
        label { class: "dialog-field",
            "{label}"
            input {
                value: "{value}",
                maxlength: 256,
                onmounted: move |event| if initial { focus(event); },
                oninput: move |event| change(event.value()),
            }
        }
    }
}

fn check(label: &str, checked: bool, mut change: impl FnMut(bool) + 'static) -> Element {
    rsx! {
        label { class: "dialog-check",
            input {
                r#type: "checkbox",
                checked,
                onchange: move |event| change(event.checked()),
            }
            "{label}"
        }
    }
}

fn radios(
    legend: &str,
    name: &'static str,
    choices: &'static [(&'static str, &'static str)],
    selected: &str,
    disabled: bool,
    change: impl Fn(&'static str) + Clone + 'static,
) -> Element {
    rsx! {
        fieldset {
            class: "dialog-options",
            disabled,
            legend { "{legend}" }
            for &(value, label) in choices {
                label {
                    input {
                        r#type: "radio",
                        name,
                        checked: selected == value,
                        onchange: {
                            let change = change.clone();
                            move |_| change(value)
                        },
                    }
                    "{label}"
                }
            }
        }
    }
}

fn use_editor<T: Clone + 'static>(
    settings: &T,
    mut error: Signal<String>,
) -> (Signal<T>, Callback<T>) {
    let mut draft = use_signal(|| settings.clone());
    let change = use_callback(move |value| {
        error.write().clear();
        draft.set(value);
    });
    (draft, change)
}

#[derive(Deserialize)]
struct Nodal {
    #[serde(flatten)]
    status: Status,
    frequency: String,
}

fn nodal(model: &Nodal, send: Callback<DialogCommand<String>>) -> Element {
    let error = use_error(&model.status);
    let (draft, update) = use_editor(&model.frequency, error);
    form(
        &model.status,
        error,
        text_field("Frequency [Hz]", &draft.read(), true, move |v| {
            update.call(v);
        }),
        send,
        move || Ok(draft.peek().clone()),
        rsx! {},
        Some("OK"),
    )
}

fn cycles(text: &str, maximum: u8) -> Option<u8> {
    let value = text.trim().parse::<f64>().ok()?;
    if value.fract() != 0. || !(1.0..=f64::from(maximum)).contains(&value) {
        return None;
    }
    value.to_string().parse().ok()
}

fn time(status: &Status, send: Callback<DialogCommand<u8>>) -> Element {
    let mut error = use_error(status);
    let mut draft = use_signal(|| "2".to_owned());
    let contents = rsx! {
        p { "Plot steady-state voltages and currents at the generator frequency. Startup transients are excluded." }
        label { class: "dialog-field",
            "Cycles"
            input {
                inputmode: "numeric",
                value: "{draft}",
                onmounted: focus,
                oninput: move |event| {
                    draft.set(event.value());
                    error.write().clear();
                },
            }
        }
    };
    form(
        status,
        error,
        contents,
        send,
        move || cycles(&draft.peek(), 100).ok_or("Choose 1 to 100 complete cycles."),
        rsx! {},
        Some("OK"),
    )
}

// A controlled field can update either a standalone draft or its parent
// batch form without keeping a second, unsynchronized copy of the input.
fn edit<T: Clone + 'static, V: 'static>(
    settings: &T,
    change: Callback<T>,
    update: fn(&mut T, V),
) -> impl Fn(V) + Clone + use<T, V> {
    let current = settings.clone();
    move |value| {
        let mut next = current.clone();
        update(&mut next, value);
        change.call(next);
    }
}
