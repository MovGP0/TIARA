use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(FlowInspector, Snapshot, InspectorCommand, render);

#[derive(Clone, Deserialize, Serialize, PartialEq)]
struct Fields {
    label: String,
    port: String,
    mask: String,
    variable: String,
    source: String,
    value: String,
    duration: String,
    micros: bool,
    bit: String,
    code: String,
}

#[derive(Deserialize)]
struct Block {
    id: u64,
    kind: String,
    description: String,
}

#[derive(Deserialize)]
struct Output {
    branch: usize,
    destination: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    id: u64,
    kind: String,
    label: String,
    title: String,
    spec: Option<String>,
    saved: Fields,
    draft: Option<Fields>,
    busy: bool,
    properties_only: bool,
    target: String,
    blocks: Vec<Block>,
    outputs: Vec<Output>,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
enum InspectorCommand {
    Edit {
        draft: Option<Fields>,
    },
    Apply,
    Delete {
        id: u64,
    },
    Connect {
        source: u64,
        branch: usize,
        destination: u64,
    },
    Disconnect {
        source: u64,
        branch: usize,
    },
}

type Sender = Callback<InspectorCommand>;
type Edit = Callback<(fn(&mut Fields, String), String)>;

fn render(view: &Snapshot, send: Sender) -> Element {
    let source = use_context::<Signal<Snapshot>>();
    let edit: Edit = use_callback(move |(update, value): (fn(&mut Fields, String), String)| {
        let draft = {
            let state = source.peek();
            let mut next = state.draft.as_ref().unwrap_or(&state.saved).clone();
            update(&mut next, value);
            (next != state.saved).then_some(next)
        };
        send.call(InspectorCommand::Edit { draft });
    });
    let values = view.draft.as_ref().unwrap_or(&view.saved);
    let id = view.id;
    let dirty = view.draft.is_some();
    let locked = view.busy || dirty || view.properties_only;
    rsx! {
        aside {
            class: "fc-inspector",
            aria_label: "Block properties",
            header {
                strong { "{view.title}" }
                span { "#{id}" }
            }
            form {
                onsubmit: move |event| {
                    event.prevent_default();
                    if dirty { send.call(InspectorCommand::Apply); }
                },
                fieldset {
                    disabled: view.busy,
                    label {
                        "User label"
                        input {
                            r#type: "text",
                            value: "{values.label}",
                            placeholder: "{view.label}",
                            oninput: move |event| edit.call((|f, v| f.label = v, event.value())),
                        }
                    }
                    {controls(view, values, edit)}
                    if dirty {
                        div {
                            class: "fc-buttons",
                            button {
                                r#type: "button",
                                onclick: move |_| send.call(InspectorCommand::Edit { draft: None }),
                                "Revert"
                            }
                            button {
                                r#type: "submit",
                                class: "fc-primary",
                                "Apply"
                            }
                        }
                    }
                }
            }
            {connections(view, locked, send)}
            div {
                class: "fc-buttons",
                button {
                    r#type: "button",
                    disabled: locked,
                    onclick: move |_| send.call(InspectorCommand::Delete { id }),
                    "Delete block"
                }
            }
        }
    }
}

fn number(
    label: &str,
    value: &str,
    max: u32,
    update: fn(&mut Fields, String),
    edit: Edit,
) -> Element {
    rsx! {
        label {
            "{label}"
            input {
                r#type: "number",
                min: "0",
                max: "{max}",
                required: true,
                value: "{value}",
                oninput: move |event| edit.call((update, event.value())),
            }
        }
    }
}

fn controls(view: &Snapshot, values: &Fields, edit: Edit) -> Element {
    let Some(kind) = view.spec.as_deref() else {
        return rsx! { p { "Only the label can be edited for this imported operation." } };
    };
    let extended = view.target == "PIC16F73";
    let max = if kind == "write" && values.port == "PORTA" {
        if extended { 63 } else { 31 }
    } else {
        255
    };
    rsx! {
        if kind == "delay" {
            div {
                class: "fc-pair",
                {number("Duration", &values.duration, u32::MAX, |f,v| f.duration = v, edit)}
                label {
                    "Unit"
                    select {
                        value: if values.micros { "us" } else { "ms" },
                        onchange: move |event| edit.call((|f,v| f.micros = v == "us", event.value())),
                        option { value: "ms", selected: !values.micros, "ms" }
                        option { value: "us", selected: values.micros, "µs" }
                    }
                }
            }
        }
        if matches!(kind, "copy" | "add" | "writeVariable" | "assign" | "testBit" | "read") {
            label {
                "Variable"
                input {
                    required: true,
                    value: "{values.variable}",
                    oninput: move |event| edit.call((|f,v| f.variable = v, event.value())),
                }
            }
        }
        if matches!(kind, "copy" | "add") {
            label {
                "Source"
                input {
                    required: true,
                    value: "{values.source}",
                    oninput: move |event| edit.call((|f,v| f.source = v, event.value())),
                }
            }
        }
        if kind == "testBit" {
            {number("Bit", &values.bit, 7, |f,v| f.bit = v, edit)}
        }
        if matches!(kind, "read" | "write" | "writeVariable") {
            div {
                class: "fc-pair",
                label {
                    "Port"
                    select {
                        value: "{values.port}",
                        onchange: move |event| edit.call((|f,v| f.port = v, event.value())),
                        for port in ["PORTA", "PORTB", "PORTC"] {
                            if port != "PORTC" || extended || values.port == port {
                                option {
                                    value: "{port}",
                                    selected: values.port == port,
                                    "{port}"
                                }
                            }
                        }
                    }
                }
                {number("Mask", &values.mask, 255, |f,v| f.mask = v, edit)}
            }
        }
        if matches!(kind, "write" | "assign") {
            {number("Value", &values.value, max, |f,v| f.value = v, edit)}
        }
        if kind == "code" {
            label {
                "Assembly"
                textarea {
                    rows: "6",
                    spellcheck: "false",
                    value: "{values.code}",
                    oninput: move |event| edit.call((|f,v| f.code = v, event.value())),
                }
            }
        }
    }
}

fn connections(view: &Snapshot, locked: bool, send: Sender) -> Element {
    let labels: &[&str] = match view.kind.as_str() {
        "stop" => return rsx! {},
        "testBit" | "compare" => &["Yes", "No"],
        _ => &["Next"],
    };
    let source = view.id;
    let destinations = [0, 1].map(|branch| {
        view.outputs
            .iter()
            .find(|edge| edge.branch == branch)
            .map(|edge| edge.destination)
    });
    rsx! {
        fieldset {
            class: "fc-targets",
            disabled: locked,
            legend { "Connections" }
            for (branch, label) in labels.iter().enumerate() {
                label {
                    "{label}"
                    select {
                        disabled: branch == 1 && destinations[0].is_none(),
                        value: destinations[branch].map_or_else(String::new, |id| id.to_string()),
                        onchange: move |event| {
                            send.call(event.value().parse().map_or(
                                InspectorCommand::Disconnect { source, branch },
                                |destination| InspectorCommand::Connect { source, branch, destination },
                            ));
                        },
                        option {
                            value: "",
                            selected: destinations[branch].is_none(),
                            disabled: branch == 0 && destinations[1].is_some(),
                            "Unconnected"
                        }
                        for block in &view.blocks {
                            if Some(block.id) == destinations[branch] || (block.id != source && block.kind != "start") {
                                option {
                                    value: "{block.id}",
                                    selected: Some(block.id) == destinations[branch],
                                    "{block.description}"
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
