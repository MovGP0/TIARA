//! Shared front-panel widgets mounted by existing instrument controllers.
use super::{input_element, slot};
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};
use wasm_bindgen::JsCast;

crate::instrument_view!(PanelIndicator, Indicator, (), indicator);
crate::instrument_view!(PanelKey, KeyState, PressCommand, panel_key);
crate::instrument_view!(PanelConnector, Connector, PressCommand, connector);
crate::instrument_view!(TraceLabel, Trace, (), trace);
crate::instrument_view!(InstrumentDial, Dial, DialCommand, dial);

#[derive(Deserialize)]
struct Indicator {
    state: String,
    detail: Option<String>,
}

fn indicator(view: &Indicator, _: Callback<()>) -> Element {
    rsx! {
        div {
            role: "status",
            class: "vi-status",
            "data-state": "{view.state}",
            strong { "{view.state}" }
            if let Some(detail) = view.detail.as_deref().filter(|s| !s.is_empty()) {
                span { "{detail}" }
            }
        }
    }
}

#[derive(Serialize)]
enum PressCommand {
    Press,
    Alternate,
}

#[derive(Deserialize)]
struct KeyState {
    text: Option<String>,
    pressed: Option<bool>,
    disabled: bool,
    channel: Option<String>,
    alternate: Option<String>,
}

fn panel_key(view: &KeyState, send: Callback<PressCommand>) -> Element {
    let mut down = use_signal(|| None);
    let alternate = view.alternate.is_some();
    rsx! {
        button {
            r#type: "button",
            class: "vi-key",
            disabled: view.disabled,
            title: view.alternate.as_ref().map(|name| format!("Hold for {name}")),
            aria_pressed: view.pressed.map(|v| v.to_string()),
            "data-channel": view.channel.as_deref(),
            onpointerdown: move |event| {
                let pointer = event.as_web_event();
                down.set(
                    (pointer.is_primary() && pointer.button() == 0).then(|| pointer.time_stamp()),
                );
            },
            onpointercancel: move |_| down.set(None),
            onclick: move |event| {
                let mouse = event.as_web_event();
                let held = down
                    .write()
                    .take()
                    .is_some_and(|start| {
                        mouse.detail() > 0 && mouse.time_stamp() - start > 1000.0
                    });
                send.call(
                    if alternate && held { PressCommand::Alternate } else { PressCommand::Press },
                );
            },
            if view.pressed.is_some() {
                span { class: "vi-lamp", aria_hidden: "true" }
            }
            if let Some(text) = &view.text {
                "{text}"
            } else {
                {slot("content")}
            }
        }
    }
}

#[derive(Deserialize)]
struct Connector {
    label: String,
    channel: String,
    connection: Option<String>,
    disabled: bool,
}

fn connector(view: &Connector, send: Callback<PressCommand>) -> Element {
    let connection = view.connection.as_deref().filter(|s| !s.is_empty());
    rsx! {
        button {
            class: "vi-terminal",
            r#type: "button",
            "data-channel": "{view.channel}",
            disabled: view.disabled,
            "data-connected": "{connection.is_some()}",
            onclick: move |_| send.call(PressCommand::Press),
            span { aria_hidden: "true" }
            strong { "{view.label}" }
            small { {connection.unwrap_or("Disconnected")} }
        }
    }
}

#[derive(Deserialize)]
struct Trace {
    channel: String,
    text: Option<String>,
}

fn trace(view: &Trace, _: Callback<()>) -> Element {
    rsx! {
        span { class: "vi-trace", "data-channel": "{view.channel}",
            if let Some(text) = &view.text {
                "{text}"
            } else {
                {slot("content")}
            }
        }
    }
}

use crate::instruments::units::{editable, parse};

#[derive(Deserialize, Clone, PartialEq)]
pub struct Dial {
    pub id: String,
    pub label: String,
    pub unit: String,
    pub linked: bool,
    pub disabled: bool,
    #[serde(flatten)]
    pub scale: Scale,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
pub struct Scale {
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub coarse: f64,
    pub fine: f64,
    pub logarithmic: bool,
}

impl Scale {
    fn angle(self) -> f64 {
        let fraction = if self.min >= self.max {
            0.0
        } else if self.logarithmic {
            (self.value.ln() - self.min.ln()) / (self.max.ln() - self.min.ln())
        } else {
            (self.value - self.min) / (self.max - self.min)
        };
        fraction.mul_add(270.0, -135.0)
    }

    fn adjusted(self, start: f64, steps: f64, fine: bool) -> f64 {
        let increment = if fine { self.fine } else { self.coarse };
        let adjusted = if self.logarithmic {
            start * increment.powf(steps)
        } else {
            steps.mul_add(increment, start)
        };
        // Round detent noise before enforcing the instrument's exact limits.
        format!("{adjusted:.13e}")
            .parse::<f64>()
            .unwrap_or(start)
            .max(self.min)
            .min(self.max)
    }
}

#[derive(Clone, Copy)]
struct Drag {
    id: i32,
    start: f64,
    x: f64,
    y: f64,
    moved: bool,
}

#[derive(Serialize, Clone, Copy)]
pub struct DialCommand {
    pub value: f64,
}

fn entry(
    view: &Dial,
    mut draft: Signal<Option<String>>,
    mut invalid: Signal<bool>,
    send: Callback<DialCommand>,
) -> Element {
    let id = &view.id;
    let error = invalid();
    let disabled = view.disabled;
    let scale = view.scale;
    let unit = view.unit.clone();
    let text = draft().unwrap_or_else(|| editable(scale.value, &unit));
    let commit = use_callback(move |()| {
        if disabled {
            return;
        }
        let Some(text) = draft.peek().clone() else {
            return;
        };
        if let Some(value) = parse(&text, &unit).filter(|n| (scale.min..=scale.max).contains(n)) {
            invalid.set(false);
            draft.set(None);
            send.call(DialCommand {
                value: scale.adjusted(value, 0.0, false),
            });
        } else {
            invalid.set(true);
        }
    });
    rsx! {
        div { class: "vi-entry",
            label { r#for: "{id}",
                if view.linked {
                    span { aria_hidden: "true", class: "vi-linked", "*" }
                }
                "{view.label}"
            }
            input {
                id: "{id}",
                r#type: "text",
                spellcheck: "false",
                disabled,
                value: text,
                aria_invalid: "{error}",
                aria_describedby: error.then(|| format!("{id}-error")),
                onfocus: move |event| {
                    if let Some(field) = input_element(&event) {
                        field.select();
                    }
                },
                onblur: move |_| commit.call(()),
                oninput: move |event| {
                    invalid.set(false);
                    draft.set(Some(event.value()));
                },
                onkeydown: move |event| {
                    match event.key() {
                        Key::Escape => {
                            invalid.set(false);
                            draft.set(None);
                        }
                        Key::Enter => commit.call(()),
                        _ => return,
                    }
                    event.prevent_default();
                    event.stop_propagation();
                },
            }
            if error {
                span { role: "alert", id: "{id}-error", {format!("Enter {} to {}.",editable(scale.min,&view.unit),editable(scale.max,&view.unit))} }
            }
        }
    }
}

fn knob(target: Option<web_sys::EventTarget>) -> Option<web_sys::HtmlElement> {
    target?
        .dyn_into::<web_sys::Element>()
        .ok()?
        .closest(".vi-knob")
        .ok()??
        .dyn_into()
        .ok()
}

fn dial(view: &Dial, send: Callback<DialCommand>) -> Element {
    let mut precise = use_signal(|| false);
    let mut drag = use_signal(|| None::<Drag>);
    let mut invalid = use_signal(|| false);
    let disabled = view.disabled;
    let scale = view.scale;
    let id = &view.id;
    let mut draft = use_signal(|| None::<String>);
    use_effect(use_reactive((&view.id,), move |_| {
        draft.set(None);
        invalid.set(false);
        precise.set(false);
        drag.set(None);
    }));
    let amount = if precise() { scale.fine } else { scale.coarse };
    let step = if scale.logarithmic {
        format!("×{amount}")
    } else {
        editable(amount, &view.unit)
    };
    let display = editable(scale.value, &view.unit);
    let mut adjust = move |start, steps, small| {
        invalid.set(false);
        draft.set(None);
        send.call(DialCommand {
            value: scale.adjusted(start, steps, small),
        });
    };
    rsx! {
        div { class: "vi-dial",
            {entry(view,draft,invalid,send)}
            div { class: "vi-adjust",
                div {
                    class: "vi-knob",
                    role: "slider",
                    aria_label: "{view.label}",
                    tabindex: if disabled { "-1" } else { "0" },
                    aria_disabled: "{disabled}",
                    aria_valuemin: "{scale.min}",
                    aria_valuemax: "{scale.max}",
                    aria_valuenow: "{scale.value}",
                    aria_valuetext: "{display}",
                    aria_describedby: "{id}-help",
                    title: "Drag up or down to adjust. Press to change step size.",
                    onkeydown: move |event| dial_key(&event,disabled,scale,precise,adjust),
                    onwheel: move |event| {
                        let wheel = event.as_web_event();
                        if disabled || wheel.ctrl_key() || wheel.delta_y() == 0.0 {
                            return;
                        }
                        if knob(wheel.target()).is_some_and(|el| el.matches(":focus").unwrap_or(false)) {
                            event.prevent_default();
                            adjust(scale.value, -wheel.delta_y().signum(), precise());
                        }
                    },
                    onpointerdown: move |event| begin_drag(&event,disabled,drag,scale.value),
                    onpointermove: move |event| {
                        let p = event.as_web_event();
                        let Some(mut current) = *drag.peek() else { return };
                        if disabled || p.pointer_id() != current.id {
                            return;
                        }
                        let steps = ((current.y - f64::from(p.client_y()) + f64::from(p.client_x())
                            - current.x) / 6.0)
                            .trunc();
                        if steps == 0.0 && !current.moved {
                            return;
                        }
                        current.moved = true;
                        drag.set(Some(current));
                        adjust(current.start, steps, precise());
                    },
                    onpointerup: move |event| {
                        let Some(current) = *drag.peek() else { return };
                        if current.id != event.as_web_event().pointer_id() {
                            return;
                        }
                        if !disabled && !current.moved {
                            precise.toggle();
                        }
                        drag.set(None);
                    },
                    onpointercancel: move |_| drag.set(None),
                    onlostpointercapture: move |_| drag.set(None),
                    span { style: "transform:rotate({scale.angle()}deg)" }
                }
                span { id: "{id}-help",
                    if precise() {
                        "Fine"
                    } else {
                        "Coarse"
                    }
                    " · {step}"
                    span { class: "vi-sr", ". Press Space to switch step size." }
                }
            }
        }
    }
}

fn dial_key(
    event: &KeyboardEvent,
    disabled: bool,
    scale: Scale,
    mut precise: Signal<bool>,
    mut adjust: impl FnMut(f64, f64, bool),
) {
    if disabled {
        return;
    }
    match event.key() {
        Key::ArrowUp | Key::ArrowRight => adjust(scale.value, 1.0, precise()),
        Key::ArrowDown | Key::ArrowLeft => adjust(scale.value, -1.0, precise()),
        Key::PageUp => adjust(scale.value, 1.0, false),
        Key::PageDown => adjust(scale.value, -1.0, false),
        Key::Home => adjust(scale.min, 0.0, false),
        Key::End => adjust(scale.max, 0.0, false),
        Key::Enter => {
            if !event.is_auto_repeating() {
                precise.toggle();
            }
        }
        Key::Character(key) if key == " " => {
            if !event.is_auto_repeating() {
                precise.toggle();
            }
        }
        _ => return,
    }
    event.prevent_default();
    event.stop_propagation();
}

fn begin_drag(event: &PointerEvent, disabled: bool, mut drag: Signal<Option<Drag>>, start: f64) {
    let p = event.as_web_event();
    if disabled || p.button() != 0 || drag.peek().is_some() {
        return;
    }
    let Some(el) = knob(p.target()) else { return };
    let _ = el.focus();
    if el.set_pointer_capture(p.pointer_id()).is_ok() {
        drag.set(Some(Drag {
            id: p.pointer_id(),
            x: f64::from(p.client_x()),
            y: f64::from(p.client_y()),
            start,
            moved: false,
        }));
    }
}

#[component]
pub(crate) fn RotaryDial(view: Dial, send: Callback<DialCommand>) -> Element {
    dial(&view, send)
}
