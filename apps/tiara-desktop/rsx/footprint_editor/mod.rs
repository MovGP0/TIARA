//! Draft changes are indexed by the original record. New records have negative
//! UI keys and are submitted without an index.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

#[derive(Deserialize, Serialize, Clone)]
struct Record {
    index: i64,
    tag: String,
    text: String,
    caption: String,
    path: Option<String>,
    removable: bool,
}

#[derive(Deserialize)]
struct Definition {
    board: bool,
    name: String,
    revision: u64,
    records: Vec<Record>,
}

struct Item {
    initial: Option<Record>,
    record: Record,
    removed: bool,
    source_mm: Option<f64>,
}

impl Item {
    fn changed(&self) -> bool {
        self.removed
            || self
                .initial
                .as_ref()
                .is_none_or(|original| original.text != self.record.text)
    }

    fn marker(&self) -> &'static str {
        if self.removed {
            "−"
        } else if self.initial.is_none() {
            "+"
        } else if self.changed() {
            "•"
        } else {
            ""
        }
    }
}

#[derive(Deserialize)]
struct Attachment {
    token: u64,
    bytes: u64,
    path: String,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "Command and Event suffixes identify serialized messages"
)]
enum EditorCommand {
    SelectCommand { index: i64 },
    ModeCommand { source: bool },
    QueryCommand { query: String },
    TagCommand { tag: String },
    SourceCommand { text: String },
    AddCommand { tag: String },
    AttachCommand,
    RemoveCommand,
    RevertCommand,
    AxisCommand { axis: usize, value: String },
    ResetCommand,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
#[allow(
    clippy::enum_variant_names,
    reason = "Command and Event suffixes identify serialized messages"
)]
enum HostEvent {
    EditEvent {
        record: Record,
        #[serde(rename = "sourceMm")]
        source_mm: Option<f64>,
        raw: bool,
        file: Option<Attachment>,
    },
    AddedEvent {
        record: Record,
        file: Option<Attachment>,
    },
    UnitEvent {
        unit: String,
    },
    MoveEvent {
        point: [f64; 2],
    },
    CancelEvent,
    ConfirmEvent,
    DismissEvent,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Input {
    Control(EditorCommand),
    Host(HostEvent),
}

#[derive(Serialize, Clone, Copy)]
enum Confirmation {
    Discard,
    Remove,
}

#[derive(Serialize)]
struct Change<'a> {
    index: Option<i64>,
    text: &'a str,
}

#[derive(Serialize)]
struct Request<'a> {
    revision: u64,
    changes: Vec<Change<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    origin: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    attachments: Vec<u64>,
    error: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Model<'a> {
    path: &'a str,
    position: usize,
    source_mm: Option<f64>,
    bytes: Option<u64>,
    unit: &'a str,
}

#[derive(Serialize, Deserialize)]
struct Row {
    index: i64,
    caption: String,
    marker: String,
}

#[derive(Serialize, Deserialize)]
struct Layout {
    board: bool,
    name: String,
    query: String,
    tag: String,
    rows: Vec<Row>,
    current: Option<Record>,
    marker: String,
    source: bool,
    coordinates: [Option<f64>; 2],
    summary: String,
}

#[derive(Serialize)]
struct EditorResponse<'a> {
    version: u64,
    layout: Layout,
    request: Request<'a>,
    available: Vec<&'a Record>,
    model: Option<Model<'a>>,
    confirm: Option<Confirmation>,
    release: Vec<u64>,
    close: bool,
}

#[wasm_bindgen]
pub struct FootprintEditorSession {
    board: bool,
    name: String,
    revision: u64,
    items: Vec<Item>,
    next: i64,
    selected: Option<i64>,
    source: bool,
    query: String,
    tag: String,
    origin: [Option<f64>; 2],
    unit: String,
    files: BTreeMap<String, Attachment>,
    confirm: Option<Confirmation>,
    version: u64,
}

const ZERO: [Option<f64>; 2] = [Some(0.0); 2];

#[wasm_bindgen]
impl FootprintEditorSession {
    #[wasm_bindgen(constructor)]
    pub fn new(input: &str) -> Result<Self, JsError> {
        let Definition {
            board,
            name,
            revision,
            records,
        } = serde_json::from_str(input)?;
        let preferred = if board { "at" } else { "pad" };
        let selected = records
            .iter()
            .find(|r| r.tag == preferred)
            .or_else(|| records.first())
            .map(|r| r.index);
        Ok(Self {
            name,
            board,
            revision,
            selected,
            items: records
                .into_iter()
                .map(|record| Item {
                    initial: Some(record.clone()),
                    record,
                    removed: false,
                    source_mm: None,
                })
                .collect(),
            next: -1,
            source: false,
            query: String::new(),
            tag: "fp_line".into(),
            origin: ZERO,
            unit: "mm".into(),
            files: BTreeMap::new(),
            confirm: None,
            version: 0,
        })
    }

    pub fn tokens(&self) -> Result<String, JsError> {
        Ok(serde_json::to_string(
            &self
                .files
                .values()
                .map(|file| file.token)
                .collect::<Vec<_>>(),
        )?)
    }

    pub fn dispatch(&mut self, event: &str) -> Result<String, JsError> {
        let mut release = Vec::new();
        let mut close = false;
        if let Some(input) = serde_json::from_str::<Option<Input>>(event)? {
            match input {
                Input::Control(command) => self.control(command, &mut release),
                Input::Host(HostEvent::CancelEvent) => {
                    if self.items.iter().any(Item::changed) || self.origin != ZERO {
                        self.confirm = Some(Confirmation::Discard);
                    } else {
                        close = true;
                    }
                }
                Input::Host(HostEvent::ConfirmEvent) => match self.confirm.take() {
                    Some(Confirmation::Discard) => close = true,
                    Some(Confirmation::Remove) => self.remove(&mut release),
                    None => {}
                },
                Input::Host(HostEvent::DismissEvent) => self.confirm = None,
                Input::Host(HostEvent::MoveEvent { point }) => {
                    self.origin = point.map(Some);
                    self.version += 1;
                }
                Input::Host(HostEvent::UnitEvent { unit }) => self.unit = unit,
                Input::Host(HostEvent::AddedEvent { mut record, file }) => {
                    self.stage(file, &mut release);
                    record.index = self.next;
                    self.next -= 1;
                    self.select(Some(record.index));
                    self.items.push(Item {
                        initial: None,
                        record,
                        source_mm: None,
                        removed: false,
                    });
                    self.query.clear();
                    self.version += 1;
                }
                Input::Host(HostEvent::EditEvent {
                    record,
                    source_mm,
                    raw,
                    file,
                }) => {
                    self.edit(record, source_mm, raw, file, &mut release);
                }
            }
        }
        let request = self.request();
        let layout = self.layout(&request);
        Ok(serde_json::to_string(&EditorResponse {
            version: self.version,
            layout,
            request,
            available: self
                .items
                .iter()
                .filter(|item| !item.removed)
                .map(|item| &item.record)
                .collect(),
            model: self.model(),
            confirm: self.confirm,
            release,
            close,
        })?)
    }
}

impl FootprintEditorSession {
    const fn select(&mut self, index: Option<i64>) {
        self.selected = index;
        self.source = false;
    }

    fn position(&self) -> Option<usize> {
        self.items
            .iter()
            .position(|item| Some(item.record.index) == self.selected)
    }

    fn control(&mut self, command: EditorCommand, release: &mut Vec<u64>) {
        match command {
            EditorCommand::SelectCommand { index } => self.select(Some(index)),
            EditorCommand::ModeCommand { source } => self.source = source,
            EditorCommand::QueryCommand { query } => self.query = query,
            EditorCommand::TagCommand { tag } => self.tag = tag,
            EditorCommand::RemoveCommand => self.confirm = Some(Confirmation::Remove),
            EditorCommand::RevertCommand => {
                if let Some(index) = self.position() {
                    self.retire(index, release);
                    let item = &mut self.items[index];
                    if let Some(original) = &item.initial {
                        item.record.clone_from(original);
                        item.removed = false;
                        item.source_mm = None;
                        self.version += 1;
                    }
                }
            }
            EditorCommand::AxisCommand { axis, value } => {
                if let Some(coordinate) = self.origin.get_mut(axis) {
                    *coordinate = value.parse::<f64>().ok().filter(|n| n.is_finite());
                    self.version += 1;
                }
            }
            EditorCommand::ResetCommand => {
                self.origin = ZERO;
                self.version += 1;
            }
            // The adapter runs the shared record codec and file picker.
            EditorCommand::SourceCommand { .. }
            | EditorCommand::AddCommand { .. }
            | EditorCommand::AttachCommand => {}
        }
    }

    fn stage(&mut self, file: Option<Attachment>, release: &mut Vec<u64>) {
        if let Some(file) = file {
            let token = file.token;
            if let Some(previous) = self.files.insert(file.path.clone(), file)
                && previous.token != token
            {
                release.push(previous.token);
            }
        }
    }

    // Keep references through incomplete raw edits. Retire only explicit
    // replacements, removals and reversions, and only after the last user.
    fn retire(&mut self, index: usize, release: &mut Vec<u64>) {
        let Some(path) = self.items[index].record.path.as_ref() else {
            return;
        };
        if self
            .items
            .iter()
            .enumerate()
            .any(|(i, item)| i != index && !item.removed && item.record.path.as_ref() == Some(path))
        {
            return;
        }
        if let Some(file) = self.files.remove(path) {
            release.push(file.token);
        }
    }

    fn edit(
        &mut self,
        record: Record,
        source_mm: Option<f64>,
        raw: bool,
        file: Option<Attachment>,
        release: &mut Vec<u64>,
    ) {
        let Some(index) = self
            .position()
            .filter(|&i| self.items[i].record.index == record.index)
        else {
            if let Some(file) = file {
                release.push(file.token);
            }
            return;
        };
        let same_path = self.items[index].record.path == record.path;
        if file.is_some() && !same_path {
            self.retire(index, release);
        }
        let keep = same_path && !raw && file.is_none();
        self.stage(file, release);
        let item = &mut self.items[index];
        item.source_mm = source_mm.or(if keep { item.source_mm } else { None });
        item.record = record;
        self.version += 1;
    }

    fn remove(&mut self, release: &mut Vec<u64>) {
        if let Some(index) = self.position() {
            self.retire(index, release);
            if self.items[index].initial.is_some() {
                self.items[index].removed = true;
            } else {
                self.items.remove(index);
                self.select(self.items.last().map(|item| item.record.index));
            }
            self.version += 1;
        }
    }

    fn model(&self) -> Option<Model<'_>> {
        let index = self.position()?;
        let item = &self.items[index];
        if item.removed || self.board {
            return None;
        }
        let path = item.record.path.as_deref()?;
        Some(Model {
            path,
            unit: &self.unit,
            source_mm: item.source_mm,
            bytes: self.files.get(path).map(|file| file.bytes),
            position: self.items[..index]
                .iter()
                .filter(|row| row.record.tag == "model" && !row.removed)
                .count(),
        })
    }

    fn request(&self) -> Request<'_> {
        let mut changes = Vec::new();
        let mut attachments = Vec::new();
        for item in self.items.iter().filter(|item| item.changed()) {
            let text = if item.removed {
                ""
            } else if item.record.text.is_empty() {
                " "
            } else {
                &item.record.text
            };
            changes.push(Change {
                index: item.initial.as_ref().map(|r| r.index),
                text,
            });
            if !item.removed
                && let Some(file) = item
                    .record
                    .path
                    .as_ref()
                    .and_then(|path| self.files.get(path))
                && !attachments.contains(&file.token)
            {
                attachments.push(file.token);
            }
        }
        let origin = match self.origin {
            [Some(x), Some(y)] if self.origin != ZERO => Some([x, y]),
            _ => None,
        };
        let error = if self.origin != ZERO
            && origin.is_none_or(|point| !point.into_iter().all(valid_coordinate))
        {
            Some("Enter both origin coordinates in mm, with up to six decimal places.")
        } else if changes
            .iter()
            .any(|change| !change.text.is_empty() && change.text.trim().is_empty())
        {
            Some("Enter a record or use Remove item.")
        } else {
            None
        };
        Request {
            revision: self.revision,
            changes,
            origin,
            attachments,
            error,
        }
    }

    fn layout(&self, request: &Request<'_>) -> Layout {
        let query = self.query.trim().to_lowercase();
        let rows = self
            .items
            .iter()
            .filter(|item| {
                format!("{} {}", item.record.caption, item.record.tag)
                    .to_lowercase()
                    .contains(&query)
            })
            .map(|item| Row {
                index: item.record.index,
                caption: item.record.caption.clone(),
                marker: item.marker().into(),
            })
            .collect();
        let current = self.position().map(|i| &self.items[i]);
        let mut parts = Vec::new();
        match request.changes.len() {
            0 => {}
            1 => parts.push("1 item changed".into()),
            count => parts.push(format!("{count} items changed")),
        }
        if self.origin != ZERO {
            parts.push("Origin moved".into());
        }
        Layout {
            board: self.board,
            name: self.name.clone(),
            query: self.query.clone(),
            tag: self.tag.clone(),
            rows,
            current: current.map(|item| {
                let mut record = item.record.clone();
                record.removable = item.initial.as_ref().is_none_or(|r| r.removable);
                record
            }),
            marker: current.map_or("", Item::marker).into(),
            source: self.source,
            coordinates: self.origin,
            summary: parts.join(" · "),
        }
    }
}

#[allow(
    clippy::float_cmp,
    reason = "Only exact nanometre round trips are valid footprint coordinates"
)]
fn valid_coordinate(value: f64) -> bool {
    let nm = js_sys::Math::round(value * 1e6);
    nm.abs() <= 9_007_199_254_740_991.0 && nm / 1e6 == value
}

#[derive(Deserialize)]
struct Snapshot {
    layout: Layout,
    layer: String,
    tags: Vec<(String, String)>,
    model: bool,
    preview: Preview,
}

#[derive(Deserialize)]
enum Preview {
    Waiting,
    Error,
    Ready,
}

type SendCommand = Callback<EditorCommand>;
crate::instrument_view!(FootprintEditorView, Snapshot, EditorCommand, render);

fn render(view: &Snapshot, send: SendCommand) -> Element {
    let layout = &view.layout;
    rsx! {
        div {class:"fe-heading",
            strong {"{layout.name}"}
            span {
                if layout.board {"Board"} else {"Library"}
                " · {view.layer} · mm / °"
            }
        }
        div {class:"fe-grid",
            {navigation(view,send)}
            section {class:"fe-form",
                if layout.current.is_none() {p {"Add an item to start editing."}}
                for record in layout.current.iter() {
                    div {
                        key:"{record.index}",
                        style:"display:contents",
                        {form(record,layout,send)}
                    }
                }
            }
            {preview(view,send)}
        }
    }
}

fn navigation(view: &Snapshot, send: SendCommand) -> Element {
    let layout = &view.layout;
    let selected = layout.current.as_ref().map(|record| record.index);
    let tag = if view.tags.iter().any(|(tag, _)| *tag == layout.tag) {
        layout.tag.clone()
    } else {
        "fp_line".into()
    };
    let add_tag = tag.clone();
    rsx! {
        div {class:"fe-index",
            input {
                r#type:"search",
                aria_label:"Find footprint item",
                placeholder:"Find item…",
                value:"{layout.query}",
                oninput:move |event|send.call(EditorCommand::QueryCommand{query:event.value()}),
            }
            nav {aria_label:"Footprint items",
                for row in &layout.rows {
                    {
                        let index = row.index;
                        rsx!{
                            button {
                                key:"{index}",
                                r#type:"button",
                                aria_pressed:(selected==Some(index)).to_string(),
                                title:"{row.caption}",
                                class:(row.marker=="−").then_some("fe-removed"),
                                onclick:move |_|send.call(EditorCommand::SelectCommand{index}),
                                span {"{row.caption}"}
                                if !row.marker.is_empty() {b {aria_hidden:"true","{row.marker}"}}
                            }
                        }
                    }
                }
            }
            if !layout.board {
                button {
                    r#type:"button",
                    title:"Embed a STEP, VRML, STL or SketchUp file in this footprint",
                    onclick:move |_|send.call(EditorCommand::AttachCommand),
                    "Attach 3D model…"
                }
            }
            div {class:"fe-row",
                select {
                    aria_label:"New item",
                    value:"{tag}",
                    onchange:move |event|send.call(EditorCommand::TagCommand{tag:event.value()}),
                    for (key,title) in &view.tags {
                        option {
                            key:"{key}",
                            value:"{key}",
                            selected:*key==tag,
                            "{title}"
                        }
                    }
                }
                button {
                    r#type:"button",
                    onclick:move |_|send.call(EditorCommand::AddCommand{tag:add_tag.clone()}),
                    "Add"
                }
            }
        }
    }
}

fn form(record: &Record, layout: &Layout, send: SendCommand) -> Element {
    rsx! {
        div {class:"fe-row",
            button {
                r#type:"button",
                aria_pressed:(!layout.source).to_string(),
                onclick:move |_|send.call(EditorCommand::ModeCommand{source:false}),
                "Fields"
            }
            button {
                r#type:"button",
                aria_pressed:layout.source.to_string(),
                onclick:move |_|send.call(EditorCommand::ModeCommand{source:true}),
                "KiCad source"
            }
            span {class:"toolbar-spacer"}
            if layout.marker!="+" {
                button {
                    r#type:"button",
                    disabled:layout.marker.is_empty(),
                    onclick:move |_|send.call(EditorCommand::RevertCommand),
                    "Revert item"
                }
            }
        }
        div {
            class:"fe-body",
            h3 {"{record.caption}"}
            if layout.marker=="−" {p {"This item will be removed. Revert it to keep it."}}
            else if layout.source {
                p {"Edit one record. Keep pad numbers, nets and identifiers unchanged."}
                textarea {
                    aria_label:"KiCad record",
                    spellcheck:"false",
                    value:"{record.text}",
                    oninput:move |event|send.call(EditorCommand::SourceCommand{text:event.value()}),
                }
            } else {
                div {"data-rsx-slot":"fields"}
            }
            if layout.marker!="−" && record.removable {
                button {
                    class:"fe-remove",
                    r#type:"button",
                    onclick:move |_|send.call(EditorCommand::RemoveCommand),
                    "Remove item…"
                }
            }
        }
    }
}

fn preview(view: &Snapshot, send: SendCommand) -> Element {
    let layout = &view.layout;
    let status = if layout.summary.is_empty() {
        "Original"
    } else {
        match view.preview {
            Preview::Waiting => "Checking changes…",
            Preview::Error => "Showing original",
            Preview::Ready => layout.summary.as_str(),
        }
    };
    rsx! {
        div {class:if view.model {"fe-preview fe-model-active"} else {"fe-preview"},
            div {class:"fe-heading",
                strong {"Preview"}
                span {role:"status","{status}"}
            }
            div {"data-rsx-slot":"alignment"}
            div {"data-rsx-slot":"preview"}
            if layout.board {
                p {"Unlock a locked footprint before moving it. Tracks are not rerouted. Review connections in KiCad."}
            } else {
                fieldset {class:"fe-origin",
                    legend {"Local origin · mm"}
                    div {class:"fe-row",
                        for (axis,name) in ["X","Y"].into_iter().enumerate() {
                            label {
                                key:"{name}",
                                "Origin {name}"
                                input {
                                    r#type:"number",
                                    step:"any",
                                    inputmode:"decimal",
                                    value:layout.coordinates[axis].map_or_else(String::new,|v|v.to_string()),
                                    oninput:move |event|send.call(EditorCommand::AxisCommand{axis,value:event.value()}),
                                }
                            }
                        }
                        button {
                            r#type:"button",
                            disabled:layout.coordinates==ZERO,
                            onclick:move |_|send.call(EditorCommand::ResetCommand),
                            "Reset origin"
                        }
                    }
                    p {"Drag the crosshair or enter its position. All fields use the original coordinates until you apply the changes."}
                }
            }
            p {
                "Changes stay in this session. Use "
                if layout.board {"Export board"} else {"Export footprint"}
                " in the Library manager to save a copy."
            }
        }
    }
}
