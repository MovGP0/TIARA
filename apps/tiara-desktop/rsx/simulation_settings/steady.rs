use super::{Editor, focus};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    id: String,
    #[serde(flatten)]
    draft: SteadyEvent,
    main_fields: Vec<Field>,
    // The main dialog can open before the solver option descriptors are supplied.
    #[serde(default)]
    option_fields: Vec<Field>,
}

#[derive(Deserialize)]
struct Field {
    caption: String,
    unit: String,
}

#[derive(Clone, Deserialize, Serialize)]
struct SteadyEvent {
    main: Main,
    options: Option<Options>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Options {
    values: [String; 7],
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Main {
    values: [String; 4],
    transient_control: String,
    draw_excitation: bool,
    integration_method: String,
    integration_order: u8,
    method: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    options: Option<Options>,
}

crate::instrument_view!(SteadyStateDialog, Snapshot, SteadyEvent, render);

fn render(view: &Snapshot, send: Callback<SteadyEvent>) -> Element {
    let editor = Editor::new(&view.draft, send);
    let draft = editor.draft.read();
    let (fields, values) = if let Some(options) = &draft.options {
        (&view.option_fields, options.values.as_slice())
    } else {
        (&view.main_fields, draft.main.values.as_slice())
    };
    rsx! {
        for (row,(field,value)) in fields.iter().zip(values).enumerate() {
            label {
                class:"dialog-field",
                "{field.caption}"
                if draft.options.is_none() || !field.unit.is_empty() {
                    " [{field.unit}]"
                }
                input {
                    value:"{value}",
                    onmounted:move |event| if row==0 {focus(event);},
                    oninput:move |event|editor.change(|next| {
                        if let Some(options)=&mut next.options {
                            options.values[row]=event.value();
                        } else {
                            next.main.values[row]=event.value();
                        }
                    }),
                }
            }
        }
        if draft.options.is_none() {
            {controls(&view.id,&draft.main,editor)}
            p {
                class:"dialog-hint",
                "Steady-state simulation is not yet available. You can edit and validate the settings; existing results stay unchanged."
            }
        }
    }
}

fn controls(id: &str, main: &Main, editor: Editor<SteadyEvent>) -> Element {
    let max_order = if main.integration_method == "trapezoidal" {
        2_u8
    } else {
        6
    };
    rsx! {
        fieldset {
            class:"dialog-options",
            legend {"Transient control"}
            for (value,label) in [
                ("calculateOperatingPoint","Calculate operating point"),
                ("useInitialConditions","Use initial conditions"),
                ("zeroInitialValues","Zero initial values"),
            ] {
                label {
                    input {
                        r#type:"radio",
                        name:"{id}-control",
                        checked:main.transient_control==value,
                        onchange:move |_|editor.change(|d| value.clone_into(&mut d.main.transient_control)),
                    }
                    "{label}"
                }
            }
            label {
                input {
                    r#type:"checkbox",
                    checked:main.draw_excitation,
                    onchange:move |event|editor.change(|d| d.main.draw_excitation=event.checked()),
                }
                "Draw excitation"
            }
        }
        fieldset {
            class:"dialog-options",
            legend {"Integration method"}
            for (value,label) in [("trapezoidal","Trapezoidal"),("gear","Gear")] {
                label {
                    input {
                        r#type:"radio",
                        name:"{id}-integration",
                        checked:main.integration_method==value,
                        onchange:move |_|editor.change(|d| {
                            value.clone_into(&mut d.main.integration_method);
                            d.main.integration_order=2;
                        }),
                    }
                    "{label}"
                }
            }
            label {
                class:"dialog-field",
                "Integration order"
                select {
                    value:"{main.integration_order}",
                    onchange:move |event| if let Ok(order)=event.value().parse() {
                        editor.change(|d| d.main.integration_order=order);
                    },
                    for order in 1..=max_order {
                        option {
                            value:"{order}",
                            selected:order==main.integration_order,
                            "{order}"
                        }
                    }
                }
            }
        }
        fieldset {
            class:"dialog-options",
            legend {"Method"}
            for (value,label) in [
                ("transient","Transient"),
                ("finiteDifferenceJacobian","Finite-difference Jacobian"),
                ("broydenUpdateJacobian","Broyden update Jacobian"),
            ] {
                label {
                    input {
                        r#type:"radio",
                        name:"{id}-method",
                        checked:main.method==value,
                        onchange:move |_|editor.change(|d| value.clone_into(&mut d.main.method)),
                    }
                    "{label}"
                }
            }
        }
    }
}
