use super::{focus, use_submit};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

const FIELDS: [(&str, &str); 7] = [
    ("parameterUnit", "Unit of parameter"),
    ("resultUnit", "Unit of result"),
    ("parameterName", "Name of parameter"),
    ("resultName", "Name of result"),
    ("leftLimit", "Left limit"),
    ("rightLimit", "Right limit"),
    ("subdivisions", "Interval subdivision"),
];

type Controls = BTreeMap<String, String>;

#[derive(Deserialize)]
struct Choice {
    value: String,
    label: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Info {
    controls: Controls,
    choices: Vec<Choice>,
    limits_enabled: bool,
}

#[derive(Deserialize)]
struct Snapshot {
    info: Info,
    revision: usize,
    sequence: usize,
    interpreter: bool,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum DrawingCommand {
    Clear,
    Accept { controls: Controls },
    Mode { value: String },
}

fn hint(controls: &Controls) -> String {
    let kind = controls["drawingType"].as_str();
    if kind == "fourier" {
        return "Interpreter Draw does not support Fourier plots.".into();
    }
    let parameter = &controls["parameterName"];
    let unit = controls["parameterUnit"].trim();
    let logarithmic = matches!(kind, "bode" | "logarithmicLinear");
    let laplace = parameter.eq_ignore_ascii_case("s")
        && (unit.eq_ignore_ascii_case("f") || unit.eq_ignore_ascii_case("hz"));
    if matches!(kind, "bode" | "amplitudeAndPhase") || laplace {
        let magnitude = if kind == "bode" {
            "Gain in dB"
        } else {
            "Linear magnitude"
        };
        let limits = if logarithmic {
            "positive"
        } else {
            "nonnegative"
        };
        format!("{magnitude} and phase in degrees. {parameter} = j·2πf. Use {limits} limits in Hz.")
    } else {
        let sweep = if logarithmic {
            "Logarithmic sweep with positive limits."
        } else {
            "Linear sweep."
        };
        format!("{sweep} For impedance, use parameter s and unit Hz.")
    }
}

crate::instrument_view!(DrawingPreferencesDialog, Snapshot, DrawingCommand, render);

fn render(view: &Snapshot, send: Callback<DrawingCommand>) -> Element {
    let mut controls = use_signal(|| view.info.controls.clone());
    let snapshot = use_context::<Signal<Snapshot>>();
    let mut revision = use_signal(|| view.revision);
    use_effect(move || {
        let reply = snapshot.read();
        if reply.revision != *revision.peek() {
            revision.set(reply.revision);
            controls.set(reply.info.controls.clone());
        }
    });
    use_submit(view.sequence, move || {
        send.call(DrawingCommand::Accept {
            controls: controls.peek().clone(),
        });
    });
    let fields = controls.read();
    let selected = &fields["drawingType"];
    let message = if view.interpreter {
        hint(&fields)
    } else {
        "Drawing settings".into()
    };
    rsx! {
        for (key, label) in FIELDS {
            label {
                class: "dialog-field",
                "{label}"
                input {
                    value: "{fields[key]}",
                    maxlength: "4096",
                    disabled: !view.info.limits_enabled && matches!(key, "leftLimit" | "rightLimit"),
                    onmounted: move |event| { if key == "parameterUnit" { focus(event); } },
                    oninput: move |event| {
                        controls.write().insert(key.into(), event.value());
                        send.call(DrawingCommand::Clear);
                    }
                }
            }
        }
        label {
            class: "dialog-field",
            "Type"
            select {
                value: "{selected}",
                onchange: move |event| send.call(DrawingCommand::Mode { value: event.value() }),
                for choice in &view.info.choices {
                    option {
                        value: "{choice.value}",
                        selected: &choice.value == selected,
                        "{choice.label}"
                    }
                }
            }
        }
        small {
            role: "status",
            color: "var(--muted)",
            overflow_wrap: "anywhere",
            "{message}"
        }
    }
}
