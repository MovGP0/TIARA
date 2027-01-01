use super::{Editor, focus};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    id: String,
    fields: OptionsEvent,
    transient_modes: Vec<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OptionsEvent {
    simulation_time_unit_text: String,
    animation_time_unit_text: String,
    single_shot_end_time_text: String,
    sound_enabled: bool,
    transient_mode_index: Option<usize>,
}

crate::instrument_view!(InteractiveOptionsDialog, Snapshot, OptionsEvent, render);

fn render(view: &Snapshot, send: Callback<OptionsEvent>) -> Element {
    let editor = Editor::new(&view.fields, send);
    let fields = editor.draft.read();
    rsx! {
        label {
            class: "dialog-field",
            "Simulation time unit (s)"
            input {
                "data-interactive-time": "simulation",
                value: "{fields.simulation_time_unit_text}",
                onmounted: focus,
                oninput: move |event| editor.change(|d| d.simulation_time_unit_text=event.value()),
            }
        }
        label {
            class: "dialog-field",
            "Animation time unit (s)"
            input {
                value: "{fields.animation_time_unit_text}",
                oninput: move |event| editor.change(|d| d.animation_time_unit_text=event.value()),
            }
        }
        label {
            class: "dialog-field",
            "End time (Single-shot) (s)"
            input {
                value: "{fields.single_shot_end_time_text}",
                oninput: move |event| editor.change(|d| d.single_shot_end_time_text=event.value()),
            }
        }
        label {
            input {
                r#type: "checkbox",
                checked: fields.sound_enabled,
                onchange: move |event| editor.change(|d| d.sound_enabled=event.checked()),
            }
            "Sound effects enabled"
        }
        fieldset {
            class: "dialog-options",
            legend { "Transient initial values" }
            for (index,label) in view.transient_modes.iter().enumerate() {
                label {
                    input {
                        r#type: "radio",
                        name: "{view.id}-initial-values",
                        checked: fields.transient_mode_index==Some(index),
                        onchange: move |_| editor.change(|d| d.transient_mode_index=Some(index)),
                    }
                    "{label}"
                }
            }
        }
    }
}
