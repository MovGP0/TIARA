use super::super::controls::input_element;
use dioxus::prelude::*;
use dioxus_web::WebEventExt;
use serde::{Deserialize, Serialize};

pub(super) struct Entry {
    pub(super) label: String,
    pub(super) value: String,
    pub(super) title: Option<String>,
    pub(super) disabled: bool,
    pub(super) compact: bool,
    pub(super) error: Option<String>,
    pub(super) id: String,
    pub(super) relation: Option<Relation>,
}
pub(super) struct Relation {
    pub(super) axis: String,
    pub(super) kind: String,
    pub(super) enabled: bool,
    pub(super) channels: [String; 2],
}
pub(super) enum EntryCommand {
    Draft(String),
    Commit,
    Cancel,
    Enable(bool),
    Kind(String),
}

pub(super) fn entry(v: &Entry, send: Callback<EntryCommand>) -> Element {
    let invalid = v.error.is_some();
    let disabled = v.disabled || v.relation.as_ref().is_some_and(|r| r.enabled);
    let label = v
        .relation
        .as_ref()
        .map_or_else(|| v.label.clone(), |r| format!("{} {}", v.label, r.kind));
    let field = rsx! {
        input {
            r#type: "text",
            spellcheck: "false",
            aria_label: label,
            disabled,
            aria_invalid: invalid.to_string(),
            aria_describedby: invalid.then(|| v.id.clone()),
            value: "{v.value}",
            title: v.title.clone(),
            onfocus: move |event| {
                if let Some(input) = input_element(&event) {
                    input.select();
                }
            },
            onblur: move |_| send.call(EntryCommand::Commit),
            oninput: move |event| send.call(EntryCommand::Draft(event.value())),
            onkeydown: move |event| {
                let command = match event.key() {
                    Key::Enter => EntryCommand::Commit,
                    Key::Escape => EntryCommand::Cancel,
                    _ => return,
                };
                event.prevent_default();
                event.stop_propagation();
                event.as_web_event().stop_propagation();
                send.call(command);
            },
        }
        if let Some(message) = &v.error {
            small {
                id: "{v.id}",
                role: "alert",
                "{message}"
            }
        }
    };
    if let Some(r) = &v.relation {
        let [a, b] = &r.channels;
        rsx! {
            div {
                class: "gen-relation",
                "data-active": r.enabled.to_string(),
                label {

                    input {
                        r#type: "checkbox",
                        aria_label: "Couple {r.axis}",
                        checked: r.enabled,
                        disabled: v.disabled || invalid,
                        onchange: move |event| send.call(EntryCommand::Enable(event.checked())),
                    }
                    "{v.label}"
                }
                select {
                    aria_label: "{v.label} relation",
                    disabled,
                    value: "{r.kind}",
                    onchange: move |event| send.call(EntryCommand::Kind(event.value())),
                    option {
                        value: "deviation",
                        selected: r.kind == "deviation",
                        "Deviation"
                    }
                    option {
                        value: "ratio",
                        selected: r.kind == "ratio",
                        "Ratio"
                    }
                }
                {field}
                if r.enabled {
                    small {

                        "CH1 {a} · CH2 {b}"
                    }
                }
            }
        }
    } else {
        rsx! {
            label {
                class: "gen-entry",
                span {
                    class: v.compact.then_some("vi-sr"),
                    "{v.label}"
                }
                {field}
            }
        }
    }
}

use crate::instruments::units;

#[derive(Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Field {
    pub id: String,
    pub label: String,
    pub unit: String,
    pub min: f64,
    pub max: f64,
    pub value: Option<f64>,
    pub disabled: bool,
    #[serde(default)]
    pub compact: bool,
    pub pulse_period: Option<f64>,
}

#[derive(Clone, Copy, Serialize)]
pub(super) struct ValueCommand {
    pub value: f64,
    pub unchanged: bool,
}

impl Field {
    fn format(&self, n: f64, short: bool) -> String {
        match self.unit.as_str() {
            "" => n.to_string(),
            "dBm" => {
                let digits = if short { 6 } else { 11 };
                let rounded = format!("{n:.digits$e}").parse::<f64>().unwrap_or(n);
                format!("{rounded} dBm")
            }
            unit => units::quantity(n, unit, if short { 7 } else { 11 }),
        }
    }

    fn validate(&self, text: &str) -> Result<f64, String> {
        let Some(n) = units::parse(text, &self.unit).filter(|n| {
            (self.min..=self.max).contains(n) && (!self.unit.is_empty() || n.fract() == 0.0)
        }) else {
            return Err(format!(
                "Enter {} to {}.",
                self.format(self.min, false),
                self.format(self.max, false)
            ));
        };
        if self.pulse_period.is_some_and(|p| n >= p - 32e-9) {
            return Err("Leave more than 32 ns before the next pulse.".into());
        }
        Ok(n)
    }
}

fn numeric(field: &Field, send: Callback<ValueCommand>) -> Element {
    let mut draft = use_signal(|| None::<String>);
    // A changed identity starts a fresh edit even when the component occupies the same slot.
    use_effect(use_reactive((&field.id,), move |_| {
        if draft.peek().is_some() {
            draft.set(None);
        }
    }));
    let shown = field
        .value
        .map_or_else(|| "—".into(), |n| field.format(n, true));
    let current = draft();
    let result = current
        .as_deref()
        .filter(|_| !field.disabled)
        .map(|s| field.validate(s));
    let error = result.and_then(Result::err);
    let config = field.clone();
    let displayed = units::parse(&shown, &field.unit);
    let dispatch = use_callback(move |event| match event {
        EntryCommand::Draft(text) => draft.set(Some(text)),
        EntryCommand::Cancel => draft.set(None),
        EntryCommand::Commit => {
            // Input and Enter can arrive before the next render.
            let text = draft.peek().clone();
            if !config.disabled
                && let Some(text) = text
                && let Ok(value) = config.validate(&text)
            {
                draft.set(None);
                send.call(ValueCommand {
                    value,
                    unchanged: Some(value) == config.value || Some(value) == displayed,
                });
            }
        }
        EntryCommand::Enable(_) | EntryCommand::Kind(_) => {}
    });
    entry(
        &Entry {
            id: field.id.clone(),
            label: field.label.clone(),
            disabled: field.disabled,
            compact: field.compact,
            title: field.value.map(|n| field.format(n, false)),
            value: current.unwrap_or(shown),
            relation: None,
            error,
        },
        dispatch,
    )
}

#[component]
pub(super) fn Numeric(field: Field, send: Callback<ValueCommand>) -> Element {
    numeric(&field, send)
}
