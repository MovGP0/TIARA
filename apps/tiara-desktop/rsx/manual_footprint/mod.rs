//! Manual footprint editor. History lives across canvas and inspector updates.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::VecDeque;
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

const DEFAULT_NAME: &str = "New_Footprint";

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Unit {
    Mm,
    Mil,
}

impl Unit {
    const fn pitches(self) -> &'static [&'static str] {
        match self {
            Self::Mm => &["0.01", "0.05", "0.1", "0.25", "0.5", "1", "1.27", "2.54"],
            Self::Mil => &["1", "5", "10", "20", "25", "50", "100"],
        }
    }

    const fn default_pitch(self) -> &'static str {
        match self {
            Self::Mm => "0.5",
            Self::Mil => "10",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    Select,
    Pad,
    Line,
    Rect,
    Circle,
    Arc,
    Text,
    Origin,
}

impl Tool {
    const ALL: [Self; 8] = [
        Self::Select,
        Self::Pad,
        Self::Line,
        Self::Rect,
        Self::Circle,
        Self::Arc,
        Self::Text,
        Self::Origin,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::Select => "Select",
            Self::Pad => "Pad",
            Self::Line => "Line",
            Self::Rect => "Rectangle",
            Self::Circle => "Circle",
            Self::Arc => "Arc",
            Self::Text => "Text",
            Self::Origin => "Origin",
        }
    }
}

// Geometry passes through unchanged. Null coordinates represent empty number fields.
#[derive(Clone, Serialize, Deserialize)]
pub struct Item {
    pub kind: Tool,
    #[serde(flatten)]
    pub fields: serde_json::Map<String, Value>,
}

impl Item {
    fn description(&self) -> String {
        match self.kind {
            Tool::Pad => self.fields["number"].as_str().unwrap_or_default().into(),
            Tool::Text => self.fields["text"].as_str().unwrap_or_default().into(),
            _ => self
                .fields
                .get("layers")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", "),
        }
    }
}

type Point = [Option<f64>; 2];

#[derive(Clone, Serialize, Deserialize)]
struct Spec {
    name: String,
    origin: Point,
    items: Vec<Item>,
}

#[derive(Clone)]
struct Entry {
    spec: Spec,
    selected: Option<usize>,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type")]
enum EditorEvent {
    Rename { name: String },
    Units { unit: Unit },
    Grid { pitch: String },
    Snap { enabled: bool },
    Inspect { enabled: bool },
    Choose { tool: Tool },
    Select { index: Option<usize> },
    Origin { point: Point },
    Place { item: Item, index: Option<usize> },
    Remove,
    Undo,
    Redo,
    Add,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent toolbar and dialog flags"
)]
struct EditorResponse<'a> {
    spec: &'a Spec,
    selected: Option<usize>,
    revision: usize,
    undo: bool,
    redo: bool,
    unit: Unit,
    pitch: &'a str,
    step: f64,
    snap: bool,
    tool: Tool,
    inspect: bool,
    changed: bool,
    pads: usize,
}

#[wasm_bindgen]
pub struct ManualFootprintSession {
    entry: Entry,
    undo: VecDeque<Entry>,
    redo: Vec<Entry>,
    field: Option<usize>,
    revision: usize,
    unit: Unit,
    pitch: String,
    snap: bool,
    tool: Tool,
    inspect: bool,
}

impl Default for ManualFootprintSession {
    fn default() -> Self {
        Self {
            entry: Entry {
                spec: Spec {
                    name: DEFAULT_NAME.into(),
                    origin: [Some(0.0); 2],
                    items: Vec::new(),
                },
                selected: None,
            },
            undo: VecDeque::new(),
            redo: Vec::new(),
            field: None,
            revision: 0,
            unit: Unit::Mm,
            pitch: Unit::Mm.default_pitch().into(),
            snap: true,
            tool: Tool::Select,
            inspect: false,
        }
    }
}

#[wasm_bindgen]
impl ManualFootprintSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn dispatch(&mut self, event: &str, field: Option<usize>) -> Result<String, JsError> {
        if let Some(event) = serde_json::from_str::<Option<EditorEvent>>(event)? {
            self.apply(event, field);
        }
        let spec = &self.entry.spec;
        let scale = if self.unit == Unit::Mm { 1.0 } else { 0.0254 };
        let step = (self.pitch.parse::<f64>()? * scale * 1e6).round() / 1e6;
        Ok(serde_json::to_string(&EditorResponse {
            spec,
            selected: self.entry.selected,
            revision: self.revision,
            undo: !self.undo.is_empty(),
            redo: !self.redo.is_empty(),
            unit: self.unit,
            pitch: &self.pitch,
            step,
            snap: self.snap,
            tool: self.tool,
            inspect: self.inspect,
            changed: !spec.items.is_empty()
                || spec.name != DEFAULT_NAME
                || spec.origin != [Some(0.0); 2],
            pads: spec
                .items
                .iter()
                .filter(|item| item.kind == Tool::Pad)
                .count(),
        })?)
    }
}

impl ManualFootprintSession {
    fn commit(&mut self, field: Option<usize>) {
        // A focused text or numeric field contributes a single undo entry.
        if field.is_none() || field != self.field {
            self.undo.push_back(self.entry.clone());
            if self.undo.len() > 100 {
                self.undo.pop_front();
            }
        }
        self.field = field;
        self.redo.clear();
        self.revision += 1;
    }

    fn travel(&mut self, previous: bool) {
        if previous {
            let Some(entry) = self.undo.pop_back() else {
                return;
            };
            self.redo.push(std::mem::replace(&mut self.entry, entry));
        } else {
            let Some(entry) = self.redo.pop() else { return };
            self.undo
                .push_back(std::mem::replace(&mut self.entry, entry));
        }
        self.field = None;
        self.revision += 1;
        self.tool = Tool::Select;
    }

    fn apply(&mut self, event: EditorEvent, field: Option<usize>) {
        match event {
            EditorEvent::Rename { name } => {
                self.commit(field);
                self.entry.spec.name = name;
            }
            EditorEvent::Units { unit } => {
                self.unit = unit;
                unit.default_pitch().clone_into(&mut self.pitch);
            }
            EditorEvent::Grid { pitch } => {
                if self.unit.pitches().contains(&pitch.as_str()) {
                    self.pitch = pitch;
                }
            }
            EditorEvent::Snap { enabled } => self.snap = enabled,
            EditorEvent::Inspect { enabled } => self.inspect = enabled,
            EditorEvent::Choose { tool } => self.tool = tool,
            EditorEvent::Select { index } => {
                self.entry.selected = index;
                self.tool = Tool::Select;
            }
            EditorEvent::Origin { point } => {
                self.commit(field);
                self.entry.spec.origin = point;
                self.entry.selected = None;
                self.tool = Tool::Select;
            }
            EditorEvent::Place { item, index } => {
                let count = self.entry.spec.items.len();
                let index = index.unwrap_or(count);
                if index > count {
                    return;
                }
                self.commit(field);
                if index == count {
                    self.entry.spec.items.push(item);
                } else {
                    self.entry.spec.items[index] = item;
                }
                self.entry.selected = Some(index);
                self.tool = Tool::Select;
            }
            EditorEvent::Remove => {
                let Some(index) = self.entry.selected else {
                    return;
                };
                if index >= self.entry.spec.items.len() {
                    return;
                }
                self.commit(field);
                self.entry.spec.items.remove(index);
                self.entry.selected = self
                    .entry
                    .spec
                    .items
                    .len()
                    .checked_sub(1)
                    .map(|last| last.min(index));
                self.tool = Tool::Select;
            }
            EditorEvent::Undo => self.travel(true),
            EditorEvent::Redo => self.travel(false),
            // The shared canvas factory constructs the same item as a click.
            EditorEvent::Add => {}
        }
    }
}

#[derive(Deserialize)]
#[allow(clippy::struct_excessive_bools, reason = "Independent toolbar flags")]
struct Snapshot {
    spec: Spec,
    selected: Option<usize>,
    undo: bool,
    redo: bool,
    unit: Unit,
    pitch: String,
    snap: bool,
    tool: Tool,
    inspect: bool,
    pads: usize,
    preview: Preview,
}

#[derive(Deserialize, PartialEq, Eq)]
enum Preview {
    Pending,
    Error,
    Empty,
    Ready,
}

crate::instrument_view!(ManualFootprint, Snapshot, EditorEvent, render);

fn render(state: &Snapshot, send: Callback<EditorEvent>) -> Element {
    rsx! {
        {toolbar(state, send)}
        div {
            class: "mf-layout",
            section {
                class: "mf-main",
                div {
                    hidden: state.inspect,
                    div {
                        class: "mf-strip mf-tools",
                        role: "group",
                        aria_label: "Drawing tools",
                        for tool in Tool::ALL {
                            button {
                                r#type: "button",
                                aria_pressed: "{state.tool == tool}",
                                onclick: move |_| send.call(EditorEvent::Choose { tool }),
                                {tool.label()}
                            }
                        }
                    }
                    div { "data-rsx-slot": "canvas" }
                }
                if state.inspect {
                    section {
                        class: "mf-generated",
                        aria_label: "Generated footprint",
                        h3 { "KiCad preview · mm" }
                        if state.preview == Preview::Ready {
                            div { "data-rsx-slot": "preview" }
                        } else {
                            p {
                                if state.preview == Preview::Pending { "Checking geometry…" }
                                else if !state.spec.items.is_empty() { "Resolve the current error to preview the footprint." }
                                else { "Draw a pad to start." }
                            }
                        }
                    }
                }
                {status(state)}
                p { "Save creates a new .kicad_mod file. Check the generated layers and dimensions in Preview before fabrication." }
            }
            {inspector(state, send)}
        }
    }
}

fn status(state: &Snapshot) -> Element {
    let count = state.spec.items.len();
    let pads = state.pads;
    let label = if pads == 1 { "pad" } else { "pads" };
    let inner = state
        .spec
        .items
        .iter()
        .any(|item| item.kind == Tool::Pad && item.fields.contains_key("innerSize"));
    rsx! {
        div {
            class: "mf-strip mf-status",
            strong { "{pads} {label} · {count} items" }
            span {
                role: "status",
                if state.preview == Preview::Pending { "Checking…" }
                else if state.preview == Preview::Error { "Check dimensions" }
                else if pads == 0 { "Add a numbered pad to save" }
                else { "Ready to save" }
            }
        }
        if !state.inspect && inner {
            p {
                class: "mf-inner-hint",
                "Dashed green outlines show inner copper."
            }
        }
    }
}

fn inspector(state: &Snapshot, send: Callback<EditorEvent>) -> Element {
    let selected = state
        .selected
        .map_or_else(|| "-1".into(), |index| index.to_string());
    rsx! {
        aside {
            label {
                "Selected item"
                select {
                    aria_label: "Selected item",
                    value: "{selected}",
                    onchange: move |event| send.call(EditorEvent::Select { index: event.value().parse().ok() }),
                    option {
                        value: "-1",
                        selected: state.selected.is_none(),
                        "Origin"
                    }
                    for (index, item) in state.spec.items.iter().enumerate() {
                        option {
                            key: "{index}",
                            value: "{index}",
                            selected: state.selected == Some(index),
                            "{index + 1} · "
                            {item.kind.label()}
                            " "
                            {item.description()}
                        }
                    }
                }
            }
            if !state.inspect && !matches!(state.tool, Tool::Select | Tool::Origin) {
                button {
                    r#type: "button",
                    class: "mf-add",
                    onclick: move |_| send.call(EditorEvent::Add),
                    "Add at origin"
                }
            }
            div { "data-rsx-slot": "properties" }
        }
    }
}

fn toolbar(state: &Snapshot, send: Callback<EditorEvent>) -> Element {
    rsx! {
        div {
            class: "mf-strip mf-top",
            label {
                "Footprint name"
                input {
                    maxlength: "128",
                    value: "{state.spec.name}",
                    autocomplete: "off",
                    spellcheck: "false",
                    onmounted: move |event| async move { let _ = event.set_focus(true).await; },
                    oninput: move |event| send.call(EditorEvent::Rename { name: event.value() }),
                }
            }
            label {
                "Units"
                select {
                    aria_label: "Units",
                    value: if state.unit == Unit::Mm { "mm" } else { "mil" },
                    onchange: move |event| {
                        let unit = if event.value() == "mm" { Unit::Mm } else { Unit::Mil };
                        send.call(EditorEvent::Units { unit });
                    },
                    option {
                        value: "mm",
                        selected: state.unit == Unit::Mm,
                        "mm"
                    }
                    option {
                        value: "mil",
                        selected: state.unit == Unit::Mil,
                        "mil"
                    }
                }
            }
            label {
                "Grid"
                select {
                    aria_label: "Grid",
                    value: "{state.pitch}",
                    onchange: move |event| send.call(EditorEvent::Grid { pitch: event.value() }),
                    for &pitch in state.unit.pitches() {
                        option {
                            key: "{pitch}",
                            value: "{pitch}",
                            selected: state.pitch == pitch,
                            "{pitch}"
                        }
                    }
                }
            }
            label {
                class: "mf-check",
                input {
                    r#type: "checkbox",
                    checked: state.snap,
                    onchange: move |event| send.call(EditorEvent::Snap { enabled: event.checked() }),
                }
                "Snap"
            }
            button {
                r#type: "button",
                disabled: !state.undo,
                onclick: move |_| send.call(EditorEvent::Undo),
                "Undo"
            }
            button {
                r#type: "button",
                disabled: !state.redo,
                onclick: move |_| send.call(EditorEvent::Redo),
                "Redo"
            }
            button {
                r#type: "button",
                aria_pressed: "{!state.inspect}",
                onclick: move |_| send.call(EditorEvent::Inspect { enabled: false }),
                "Draw"
            }
            button {
                r#type: "button",
                aria_pressed: "{state.inspect}",
                onclick: move |_| send.call(EditorEvent::Inspect { enabled: true }),
                "Preview"
            }
        }
    }
}
