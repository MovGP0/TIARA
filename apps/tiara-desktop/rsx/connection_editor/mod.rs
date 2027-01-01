use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fmt::Write as _;

crate::instrument_view!(ConnectionEditor, Editor, ConnectionCommand, editor);
crate::instrument_view!(LabelInspector, Inspector, InspectorCommand, inspector);
crate::instrument_view!(NetLabelDialog, Dialog, DialogCommand, dialog_form);

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
struct End {
    id: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pin: Option<usize>,
}

#[derive(Deserialize)]
struct Binding {
    id: Option<u64>,
    end: End,
    label: String,
    error: Option<String>,
}

#[derive(Deserialize)]
struct Wire {
    id: u64,
    kind: String,
}

#[derive(Deserialize)]
struct Link {
    from: End,
    to: End,
}

#[derive(Deserialize)]
struct Part {
    id: u64,
    label: String,
    #[serde(default)]
    hidden: bool,
    pins: Vec<String>,
    numbers: Option<Vec<String>>,
    names: Option<Vec<String>>,
}

impl Part {
    fn paths(&self, index: usize) -> (String, String) {
        let number = self
            .numbers
            .as_ref()
            .and_then(|values| values.get(index))
            .map_or_else(|| (index + 1).to_string(), Clone::clone);
        let name = self
            .names
            .as_ref()
            .unwrap_or(&self.pins)
            .get(index)
            .filter(|name| !name.is_empty())
            .map_or_else(String::new, |name| format!("{}:{name}", self.label));
        (format!("{}.{number}", self.label), name)
    }
}

#[derive(Deserialize)]
struct Sheet {
    parts: Vec<Part>,
    wires: Vec<Wire>,
    #[serde(default)]
    labels: Vec<Binding>,
    #[serde(default)]
    links: Vec<Link>,
}

impl Sheet {
    fn part(&self, id: u64) -> Option<&Part> {
        self.parts.iter().find(|part| part.id == id)
    }

    fn endpoint(&self, end: End) -> String {
        let Some(pin) = end.pin else {
            return format!("W{}", end.id);
        };
        self.part(end.id)
            .filter(|part| (1..=part.pins.len()).contains(&pin))
            .map_or_else(String::new, |part| part.paths(pin - 1).0)
    }

    fn suggestions(&self, end: End, query: &str) -> Vec<String> {
        let mut paths = Vec::new();
        let mut seen = HashSet::new();
        let filter = query.to_lowercase();
        let mut add = |path: String| {
            if !path.is_empty()
                && path.to_lowercase().contains(&filter)
                && seen.insert(path.clone())
            {
                paths.push(path);
            }
            paths.len() >= 60
        };
        for binding in &self.labels {
            add(binding.label.clone());
        }
        for wire in &self.wires {
            if wire.kind != "Bus" && wire.id != end.id && add(format!("W{}", wire.id)) {
                return paths;
            }
        }
        for part in self
            .parts
            .iter()
            .filter(|part| !part.hidden && !part.label.is_empty())
        {
            for index in 0..part.pins.len() {
                if part.id == end.id && end.pin == Some(index + 1) {
                    continue;
                }
                let (numbered, named) = part.paths(index);
                add(numbered);
                if add(named) {
                    return paths;
                }
            }
        }
        paths
    }

    fn pin_label(&self, part: &Part, index: usize) -> String {
        let (mut text, named) = part.paths(index);
        if !named.is_empty() {
            let _ = write!(text, " · {named}");
        }
        let end = End {
            id: part.id,
            pin: Some(index + 1),
        };
        let labels = self
            .labels
            .iter()
            .filter(|binding| binding.end == end)
            .map(|binding| binding.label.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        if !labels.is_empty() {
            let _ = write!(text, " → {labels}");
        }
        text
    }

    fn peers(&self, end: End) -> String {
        self.links
            .iter()
            .filter_map(|link| {
                if link.from == end {
                    Some(self.endpoint(link.to))
                } else if link.to == end {
                    Some(self.endpoint(link.from))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Deserialize)]
struct Editor {
    owner: String,
    sheet: Sheet,
    id: u64,
    pin: Option<usize>,
    disabled: bool,
}

#[derive(Clone, Serialize)]
enum ConnectionCommand {
    Pin(usize),
    Add(End),
    Apply {
        end: End,
        index: Option<usize>,
        label: String,
    },
}

fn editor(model: &Editor, send: Callback<ConnectionCommand>) -> Element {
    let sheet = &model.sheet;
    let part = model.pin.and_then(|_| sheet.part(model.id));
    if model.pin.is_some() && part.is_none_or(|part| part.pins.is_empty()) {
        return rsx! {};
    }
    let end = End {
        id: model.id,
        pin: part.map(|part| {
            model
                .pin
                .filter(|pin| (1..=part.pins.len()).contains(pin))
                .unwrap_or(1)
        }),
    };
    let peers = sheet.peers(end);
    let mut fields = sheet
        .labels
        .iter()
        .enumerate()
        .filter(|(_, binding)| binding.end == end)
        .map(|(index, _)| Some(index))
        .collect::<Vec<_>>();
    if fields.is_empty() {
        fields.push(None);
    }
    rsx! {
        section {
            class: "connection-editor",
            "aria-label": "Virtual connections",
            strong { "Virtual connections" }
            if let Some(part) = part {
                select {
                    "aria-label": "Connection pin",
                    value: end.pin.unwrap_or(1).to_string(),
                    onchange: move |event| {
                        if let Ok(pin) = event.value().parse() {
                            send.call(ConnectionCommand::Pin(pin));
                        }
                    },
                    for index in 0..part.pins.len() {
                        option {
                            value: "{index + 1}",
                            selected: end.pin == Some(index + 1),
                            {sheet.pin_label(part, index)}
                        }
                    }
                }
            } else {
                span { "Wire " code { "W{end.id}" } }
            }
            for index in fields {
                {
                    let binding = index.and_then(|index| sheet.labels.get(index));
                    let key = format!("{}:{}:{:?}:{:?}:{:?}", model.owner, end.id, end.pin,
                        binding.and_then(|item| item.id), binding.map(|item| &item.label));
                    rsx! {
                        LabelField {
                            key: "{key}",
                            end,
                            binding_index: index,
                            send,
                        }
                    }
                }
            }
            if !peers.is_empty() {
                p { class: "connection-peers", "Connected to {peers}" }
            }
            button {
                r#type: "button",
                disabled: model.disabled,
                onclick: move |_| send.call(ConnectionCommand::Add(end)),
                "Add label…"
            }
            details {
                summary { "How to connect" }
                p { "Use the same name on two or more pins or wires. Names are case-sensitive." }
                p {
                    "To link directly, enter a wire ID such as " code { "W12" }
                    " or a pin path. Use " code { "Q1.4" }
                    " for pin number 4 and " code { "Q1:4" } " for a pin named 4."
                }
                p {
                    "Use the full reference for nested parts, such as " code { "=U+A-S-Q1:OUT" }
                    ". Use " code { "@W12" } " to treat W12 as a name."
                }
            }
        }
    }
}

#[component]
fn LabelField(
    end: End,
    binding_index: Option<usize>,
    send: Callback<ConnectionCommand>,
) -> Element {
    // All label fields share the bridge's sheet snapshot. A keyed component
    // keeps each draft local until that particular binding is acknowledged.
    let model = use_context::<Signal<Editor>>();
    let state = model.read();
    let binding = binding_index.and_then(|index| state.sheet.labels.get(index));
    let label = binding.map_or("", |binding| binding.label.as_str());
    let mut value = use_signal(|| label.to_owned());
    let mut focused = use_signal(|| false);
    let changed = value.read().trim() != label;
    let error = binding
        .and_then(|item| item.error.as_deref())
        .filter(|error| !changed && !error.is_empty());
    let list = format!(
        "connection-label-{}-{}",
        end.id,
        binding_index.unwrap_or_default()
    );
    let disabled = state.disabled;
    let original = label.to_owned();
    rsx! {
        form {
            class: "connection-field",
            onsubmit: move |event| {
                event.prevent_default();
                if changed && !disabled {
                    send.call(ConnectionCommand::Apply {
                        end,
                        index: binding_index,
                        label: value.peek().trim().to_owned(),
                    });
                }
            },
            div {
                input {
                    "aria-label": "Connection label",
                    value: "{value}",
                    list: "{list}",
                    placeholder: "Name or path",
                    disabled,
                    "aria-invalid": error.is_some().to_string(),
                    "aria-describedby": error.map(|_| format!("{list}-error")),
                    onfocus: move |_| focused.set(true),
                    onblur: move |_| focused.set(false),
                    onkeydown: move |event| {
                        if event.key() == Key::Escape { value.set(original.clone()); }
                    },
                    oninput: move |event| value.set(event.value()),
                }
                datalist { id: "{list}",
                    if focused() {
                        for path in state.sheet.suggestions(end, &value.read()) {
                            option { value: "{path}" }
                        }
                    }
                }
                button {
                    r#type: "submit",
                    disabled: !changed || disabled,
                    "aria-label": "Apply connection label",
                    "Apply"
                }
            }
            if let Some(error) = error {
                p { id: "{list}-error", role: "alert", "{error}" }
            }
            if !label.is_empty() {
                button {
                    r#type: "button",
                    class: "connection-remove",
                    disabled,
                    onclick: move |_| send.call(ConnectionCommand::Apply {
                        end,
                        index: binding_index,
                        label: String::new(),
                    }),
                    "Remove label"
                }
            }
        }
    }
}

#[derive(Deserialize)]
struct Inspector {
    sheet: Sheet,
    binding: Binding,
    disabled: bool,
}

#[derive(Clone, Serialize)]
enum InspectorCommand {
    Edit,
    Add,
    Remove,
}

fn inspector(model: &Inspector, send: Callback<InspectorCommand>) -> Element {
    let name = model.sheet.endpoint(model.binding.end);
    rsx! {
        section {
            class: "connection-editor",
            "aria-label": "Net label properties",
            strong { "Net label" }
            span { "{name} → " code { "{model.binding.label}" } }
            if let Some(error) = model.binding.error.as_deref().filter(|error| !error.is_empty()) {
                p { role: "alert", "{error}" }
            }
            button {
                r#type: "button",
                disabled: model.disabled,
                onclick: move |_| send.call(InspectorCommand::Edit),
                "Edit label…"
            }
            button {
                r#type: "button",
                disabled: model.disabled,
                onclick: move |_| send.call(InspectorCommand::Add),
                "Add label…"
            }
            button {
                r#type: "button",
                disabled: model.disabled,
                onclick: move |_| send.call(InspectorCommand::Remove),
                "Remove label"
            }
            p { "Drag the label to move its text. The connection stays on {name}." }
        }
    }
}

#[derive(Deserialize)]
struct Target {
    end: End,
    existing: Option<Binding>,
}

#[derive(Deserialize)]
struct Failure {
    attempt: u32,
    message: String,
}

#[derive(Deserialize)]
struct Dialog {
    sheet: Sheet,
    target: Target,
    busy: bool,
    failure: Failure,
}

#[derive(Clone, Serialize)]
enum DialogCommand {
    Close,
    Apply(String),
}

fn dialog_form(model: &Dialog, send: Callback<DialogCommand>) -> Element {
    let existing = model.target.existing.as_ref();
    let label = existing.map_or("", |binding| binding.label.as_str());
    let mut value = use_signal(|| label.to_owned());
    let mut dismissed = use_signal(|| None);
    let attempt = model.failure.attempt;
    let error = if dismissed() == Some(attempt) {
        ""
    } else if attempt == 0 {
        existing
            .and_then(|binding| binding.error.as_deref())
            .unwrap_or_default()
    } else {
        &model.failure.message
    };
    let (title, submit) = if existing.is_some() {
        ("Edit net label", "Save label")
    } else {
        ("Add net label", "Add label")
    };
    let busy = model.busy;
    let name = model.sheet.endpoint(model.target.end);
    let disabled = busy || value.read().trim().is_empty() || value.read().trim() == label;
    rsx! {
        form {
            onsubmit: move |event| {
                event.prevent_default();
                if !disabled {
                    send.call(DialogCommand::Apply(value.peek().trim().to_owned()));
                }
            },
            header {
                h2 { id: "net-label-title", "{title}" }
                button {
                    r#type: "button",
                    "aria-label": "Close {title}",
                    disabled: busy,
                    onclick: move |_| send.call(DialogCommand::Close),
                    "×"
                }
            }
            fieldset {
                class: "dialog-fields",
                disabled: busy,
                label {
                    "Net name or path on {name}"
                    input {
                        value: "{value}",
                        list: "net-label-paths",
                        placeholder: "OUT",
                        onmounted: move |event| async move {
                            let _ = event.set_focus(true).await;
                        },
                        oninput: move |event| {
                            value.set(event.value());
                            dismissed.set(Some(attempt));
                        },
                    }
                }
                datalist { id: "net-label-paths",
                    for path in model.sheet.suggestions(model.target.end, &value.read()) {
                        option { value: "{path}" }
                    }
                }
                p { "Matching names connect pins and wires. Names are case-sensitive. Add more labels to connect this point to multiple targets." }
                p {
                    "Use " code { "Q1.4" } " for pin number 4, " code { "Q1:4" }
                    " for a pin named 4 or " code { "W12" } " for wire 12."
                }
            }
            if !error.is_empty() {
                p { class: "dialog-error", role: "alert", "{error}" }
            }
            {dialog_actions(busy, disabled, existing.is_some(), submit, send)}
        }
    }
}

fn dialog_actions(
    busy: bool,
    disabled: bool,
    editing: bool,
    submit: &str,
    send: Callback<DialogCommand>,
) -> Element {
    rsx! {
        footer {
            span { class: "toolbar-spacer" }
            if editing {
                button {
                    r#type: "button",
                    disabled: busy,
                    onclick: move |_| send.call(DialogCommand::Apply(String::new())),
                    "Remove label"
                }
            }
            button {
                r#type: "button",
                disabled: busy,
                onclick: move |_| send.call(DialogCommand::Close),
                "Cancel"
            }
            button {
                r#type: "submit",
                class: "primary",
                disabled,
                if busy { "Running…" } else { "{submit}" }
            }
        }
    }
}
