use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct Reference {
    label: String,
    disabled: bool,
}

#[derive(Serialize)]
struct RenameCommand {
    label: String,
}

crate::instrument_view!(ComponentReferenceField, Reference, RenameCommand, reference);

fn reference(view: &Reference, send: Callback<RenameCommand>) -> Element {
    let mut name = use_signal(|| view.label.clone());
    let disabled = view.disabled || *name.read() == view.label;
    rsx! {
        form {
            class: "component-reference",
            onkeydown: move |event| event.stop_propagation(),
            onsubmit: move |event| {
                event.prevent_default();
                if !disabled { send.call(RenameCommand { label: name() }); }
            },
            label { "Reference"
                input {
                    value: "{name}",
                    maxlength: 256,
                    disabled: view.disabled,
                    oninput: move |event| name.set(event.value()),
                }
            }
            button {
                r#type: "submit",
                disabled,
                "Rename"
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
struct Point {
    x: i32,
    y: i32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Placement {
    at: Point,
    rotation: String,
    rotation_id: String,
    disabled: bool,
    rotation_disabled: bool,
}

#[derive(Serialize)]
struct PlacementCommand {
    at: Point,
    rotation: String,
}

fn coordinate(text: &str) -> Option<i32> {
    let value = text.parse::<f64>().ok()?;
    if value.fract() != 0. {
        return None;
    }
    value.to_string().parse().ok()
}

crate::instrument_view!(
    ComponentPlacementFields,
    Placement,
    PlacementCommand,
    placement
);

fn placement(view: &Placement, send: Callback<PlacementCommand>) -> Element {
    let mut x = use_signal(|| view.at.x.to_string());
    let mut y = use_signal(|| view.at.y.to_string());
    let mut rotation = use_signal(|| view.rotation.clone());
    let point = coordinate(&x.read())
        .zip(coordinate(&y.read()))
        .map(|(x, y)| Point { x, y });
    let enabled = !view.disabled
        && point.is_some_and(|at| at != view.at || *rotation.read() != view.rotation);
    let rotations = ["None", "Quarter", "Half", "ThreeQuarters"];
    rsx! {
        form {
            class: "component-placement",
            onkeydown: move |event| event.stop_propagation(),
            onsubmit: move |event| {
                event.prevent_default();
                if let Some(at) = point.filter(|_| enabled) {
                    send.call(PlacementCommand { at, rotation: rotation() });
                }
            },
            fieldset {
                disabled: view.disabled,
                legend { "Position (grid)" }
                div { class: "component-position",
                    label { "X"
                        input {
                            r#type: "number",
                            required: true,
                            min: i32::MIN,
                            max: i32::MAX,
                            step: 1,
                            value: "{x}",
                            oninput: move |event| x.set(event.value()),
                        }
                    }
                    label { "Y"
                        input {
                            r#type: "number",
                            required: true,
                            min: i32::MIN,
                            max: i32::MAX,
                            step: 1,
                            value: "{y}",
                            oninput: move |event| y.set(event.value()),
                        }
                    }
                }
                div { class: "component-rotation",
                    label { r#for: "{view.rotation_id}", "Rotation" }
                    select {
                        id: "{view.rotation_id}",
                        value: "{rotation}",
                        disabled: view.rotation_disabled,
                        onchange: move |event| rotation.set(event.value()),
                        for (index, option) in rotations.iter().enumerate() {
                            option {
                                value: "{option}",
                                selected: rotation.read().as_str() == *option,
                                "{index * 90}°"
                            }
                        }
                    }
                }
                if point.is_none() {
                    p { class: "component-position-error", "Enter whole grid coordinates within the supported range." }
                }
                button {
                    r#type: "submit",
                    disabled: !enabled,
                    "Apply placement"
                }
            }
        }
    }
}

#[derive(Deserialize)]
pub struct Rail {
    pub list: String,
    pub label: String,
    group: String,
    suggestions: std::collections::BTreeMap<String, Vec<String>>,
    dialog: bool,
}

crate::instrument_view!(RailValueField, Rail, (), rail);

fn rail(view: &Rail, _: Callback<()>) -> Element {
    rail_field(view, rsx! { span { "data-rsx-slot": "input" } })
}

pub fn rail_field(view: &Rail, input: Element) -> Element {
    let suggestions = view.suggestions.get(&view.group).into_iter().flatten();
    let mut names = vec![&view.label];
    for suggestion in suggestions {
        if !names.contains(&suggestion) {
            names.push(suggestion);
        }
    }
    let hint = "Matching net labels connect without a wire.";
    rsx! {
        label {
            class: if view.dialog { "dialog-field" } else { "value-field" },
            "Value (net label)"
            {input}
        }
        datalist {
            id: "{view.list}",
            for name in names {
                option { value: "{name}" }
            }
        }
        if view.dialog {
            small { id: "{view.list}-hint", "{hint}" }
        } else {
            p { id: "{view.list}-hint", class: "value-field", "{hint}" }
        }
    }
}
