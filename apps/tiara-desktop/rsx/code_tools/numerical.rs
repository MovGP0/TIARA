use super::focus;
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(NumericalFormatDialog, Snapshot, NumericalEvent, render);

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Controls {
    notation: usize,
    angle: usize,
    complex: usize,
    imaginary: usize,
    precision: String,
    differentiation_step: String,
    integration_subdivisions: String,
    allow_component_values: bool,
}

impl Controls {
    fn defaults(permission: bool) -> Self {
        Self {
            notation: 0,
            angle: 1,
            complex: 0,
            imaginary: 1,
            precision: "4".into(),
            differentiation_step: "0.01".into(),
            integration_subdivisions: "100".into(),
            allow_component_values: permission,
        }
    }
}

#[derive(Deserialize)]
struct Snapshot {
    initial: Controls,
    help: String,
    design: bool,
    partial: bool,
    permission: bool,
    reset: u32,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum NumericalEvent {
    DraftEvent { values: Controls },
}

#[derive(Clone, Copy)]
enum Field {
    Notation,
    Angle,
    Complex,
    Imaginary,
    Precision,
    Step,
    Subdivisions,
    Permission,
}

fn display(values: &Controls, help: &str, edit: Callback<(Field, String)>) -> Element {
    let choices: [(Field, &str, usize, &[&str]); 4] = [
        (
            Field::Notation,
            "Notation",
            values.notation,
            &["SCL · Scaled", "FIX · Fixed", "EXP · Exponential"],
        ),
        (
            Field::Angle,
            "Angle unit",
            values.angle,
            &["DEG · Degrees", "RAD · Radians"],
        ),
        (
            Field::Complex,
            "Complex format",
            values.complex,
            &["Algebraic", "Polar"],
        ),
        (
            Field::Imaginary,
            "Imaginary unit",
            values.imaginary,
            &["i", "j"],
        ),
    ];
    rsx! {
        fieldset {
            legend { "Display" }
            div {
                class: "numerical-grid",
                for (field, label, selected, options) in choices {
                    label {
                        "{label}"
                        select {
                            value: "{selected}",
                            onmounted: move |event| if matches!(field, Field::Notation) { focus(event); },
                            onchange: move |event| edit.call((field, event.value())),
                            for (index, option) in options.iter().enumerate() {
                                option {
                                    value: "{index}",
                                    selected: index == selected,
                                    "{option}"
                                }
                            }
                        }
                    }
                }
                label {
                    "Display precision"
                    input {
                        value: "{values.precision}",
                        inputmode: "numeric",
                        aria_describedby: "{help}-precision",
                        oninput: move |event| edit.call((Field::Precision, event.value())),
                    }
                }
                small {
                    id: "{help}-precision",
                    "Use 0 to 12 digits. Component values keep their full precision."
                }
            }
        }
    }
}

fn render(snapshot: &Snapshot, send: Callback<NumericalEvent>) -> Element {
    let mut draft = use_signal(|| snapshot.initial.clone());
    let permission = snapshot.permission;
    use_effect(use_reactive((&snapshot.reset,), move |(reset,)| {
        if reset > 0 {
            let values = Controls::defaults(permission);
            draft.set(values.clone());
            send.call(NumericalEvent::DraftEvent { values });
        }
    }));
    let edit = use_callback(move |(field, value): (Field, String)| {
        let mut values = draft.write();
        match field {
            Field::Notation => values.notation = value.parse().unwrap_or_default(),
            Field::Angle => values.angle = value.parse().unwrap_or_default(),
            Field::Complex => values.complex = value.parse().unwrap_or_default(),
            Field::Imaginary => values.imaginary = value.parse().unwrap_or_default(),
            Field::Precision => values.precision = value,
            Field::Step => values.differentiation_step = value,
            Field::Subdivisions => values.integration_subdivisions = value,
            Field::Permission => values.allow_component_values = value == "true",
        }
        send.call(NumericalEvent::DraftEvent {
            values: values.clone(),
        });
    });
    let values = draft.read();
    rsx! {
        {display(&values, &snapshot.help, edit)}
        fieldset {
            legend { "Calculation" }
            div {
                class: "numerical-grid",
                label {
                    "Differentiation step"
                    input {
                        value: "{values.differentiation_step}",
                        spellcheck: "false",
                        oninput: move |event| edit.call((Field::Step, event.value())),
                    }
                }
                label {
                    "Integration subdivisions"
                    input {
                        value: "{values.integration_subdivisions}",
                        inputmode: "numeric",
                        oninput: move |event| edit.call((Field::Subdivisions, event.value())),
                    }
                }
            }
        }
        small {
            if snapshot.design { "TIARA remembers these settings in Design Tool preferences." }
            else { "Save the Interpreter program to keep these settings in its .ipr file." }
        }
        div {
            class: "numerical-permission",
            label {
                class: "dialog-check",
                input {
                    r#type: "checkbox",
                    checked: values.allow_component_values,
                    aria_describedby: "{snapshot.help}-permission",
                    onchange: move |event| edit.call((Field::Permission, event.checked().to_string())),
                }
                "Enable modifying component values"
            }
            small {
                id: "{snapshot.help}-permission",
                "Interpreter runs can propose changes for review. Design Tool runs always apply explicitly. Both tools share this permission for the current session. It is never saved to a file."
            }
        }
        if snapshot.partial {
            small {
                role: "status",
                "Some changes have already been applied. Cancel will keep those changes."
            }
        }
    }
}
