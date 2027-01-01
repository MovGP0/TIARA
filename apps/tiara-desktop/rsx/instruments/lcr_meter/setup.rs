use super::super::controls::slot;
use super::{LcrCommand, Panel, key, status};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use wasm_bindgen::{JsCast, closure::Closure};

#[derive(Deserialize)]
struct Run {
    stopped: bool,
    saving: bool,
}
#[derive(Clone, Serialize)]
struct RunCommand {
    stopped: bool,
    reset: bool,
}
crate::instrument_view!(LcrSession, Run, RunCommand, session);
fn session(view: &Run, send: Callback<RunCommand>) -> Element {
    rsx! {
        if view.stopped { {status("stopped")} } else { {slot("live")} }
        div {class:"lcr-row",
            {key(if view.stopped {"Run"} else {"Stop"},None,false,send,RunCommand { stopped: !view.stopped, reset: false })}
            {key("Reset",None,view.saving,send,RunCommand { stopped: true, reset: true })}
        }
    }
}

pub(super) fn threshold(view: &Panel, send: Callback<LcrCommand>) -> Element {
    let (label, suffix, scale, _) = view.angle.units();
    let convert = |n| view.angle.convert(n);
    let value = convert(view.threshold);
    rsx! {
        details { class: "lcr-setup",
            summary {"Ai threshold · {value}{suffix}"}
            form {
                class: "lcr-row",
                onsubmit: move |event| {
                    event.prevent_default();
                    if let Some(FormValue::Text(text)) = event.get_first("angle")
                        && let Ok(input) = text.parse::<f64>() {
                        send.call(LcrCommand::Threshold { degrees: (input / scale).round() });
                    }
                },
                label {
                    "{label}"
                    input {
                        key: "{label}{value}",
                        r#type: "number",
                        step: "any",
                        required: true,
                        name: "angle",
                        min: convert(5.0),
                        max: convert(45.0),
                        value: "{value}",
                    }
                }
                button {
                    class: "vi-key",
                    r#type: "submit",
                    "Apply"
                }
            }
            small {"Rounded to the nearest degree."}
        }
    }
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
pub(super) struct Bounds {
    pub(super) low: u16,
    pub(super) high: u16,
}

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "lowercase")]
pub(super) enum Selection {
    Factory(u8),
    User(u8),
}

#[derive(Clone, PartialEq)]
struct Draft {
    slot: u8,
    low: String,
    high: String,
}

impl Draft {
    fn command(&self) -> Option<LcrCommand> {
        let count = |s: &str| {
            if s.bytes().all(|b| b.is_ascii_digit()) {
                s.parse::<u16>().ok()
            } else {
                None
            }
        };
        let low = count(&self.low)?;
        let high = count(&self.high)?;
        if low > high || high > 19999 {
            return None;
        }
        Some(if self.slot <= 16 {
            LcrCommand::Factory { number: self.slot }
        } else {
            LcrCommand::User {
                number: self.slot - 16,
                limits: Bounds { low, high },
            }
        })
    }
}

struct Confirmation {
    id: i32,
    _callback: Closure<dyn FnMut()>,
}

impl Drop for Confirmation {
    fn drop(&mut self) {
        if let Some(window) = web_sys::window() {
            window.clear_timeout_with_handle(self.id);
        }
    }
}

impl Confirmation {
    fn start(command: LcrCommand, finish: Callback<Option<LcrCommand>>) -> Option<Self> {
        let callback =
            Closure::wrap(Box::new(move || finish.call(Some(command))) as Box<dyn FnMut()>);
        let id = web_sys::window()?
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                callback.as_ref().unchecked_ref(),
                3000,
            )
            .ok()?;
        Some(Self {
            id,
            _callback: callback,
        })
    }
}

#[component]
pub(super) fn Limits(
    factory: [Bounds; 16],
    user: [Bounds; 16],
    selected: Option<Selection>,
    finish: Callback<Option<LcrCommand>>,
) -> Element {
    let load = move |slot: u8| {
        let bounds = if slot <= 16 {
            factory[usize::from(slot - 1)]
        } else {
            user[usize::from(slot - 17)]
        };
        Draft {
            slot,
            low: bounds.low.to_string(),
            high: bounds.high.to_string(),
        }
    };
    let mut draft = use_signal(|| {
        load(match selected {
            Some(Selection::Factory(n @ 1..=16)) => n,
            Some(Selection::User(n @ 1..=16)) => n + 16,
            _ => 1,
        })
    });
    // Only edits restart confirmation. Incoming measurements never touch the draft.
    let mut timer = use_signal(|| None::<Confirmation>);
    use_effect(move || {
        timer.set(
            draft
                .read()
                .command()
                .and_then(|cmd| Confirmation::start(cmd, finish)),
        );
    });
    let view = draft.read();
    let command = view.command();
    let locked = view.slot <= 16;
    rsx! {
        div { class: "lcr-options",
            label {
                "Limit set"
                select {
                    value: "{view.slot}",
                    onchange: move |e| {
                        if let Ok(n @ 1..=32) = e.value().parse::<u8>() { draft.set(load(n)); }
                    },
                    for (i, bank) in ["Factory", "User"].into_iter().enumerate() {
                        optgroup { label: bank,
                            for n in 1..=16 {
                                option {
                                    selected: usize::from(view.slot) == i*16+n,
                                    value: "{i*16+n}",
                                    "{bank} {n}"
                                }
                            }
                        }
                    }
                }
            }
            div { class: "lcr-row",
                label {
                    "Low"
                    input {
                        inputmode: "numeric",
                        readonly: locked,
                        value: "{view.low}",
                        oninput: move |e| draft.write().low = e.value(),
                    }
                }
                label {
                    "High"
                    input {
                        inputmode: "numeric",
                        readonly: locked,
                        value: "{view.high}",
                        oninput: move |e| draft.write().high = e.value(),
                    }
                }
            }
            if command.is_some() {small {"Hold confirms now. Sorting starts after 3 seconds of inactivity."}}
            else {small {role:"alert","Use ordered counts from 0 to 19999."}}
            div { class: "lcr-row",
                {key("Hold", None, command.is_none(), finish, command)}
                {key("Cancel", None, false, finish, None)}
            }
        }
    }
}
