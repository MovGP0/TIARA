use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

crate::instrument_view!(ComponentBarEditor, Snapshot, EditorEvent, render);

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct File {
    id: u64,
    name: String,
    installed: bool,
    dirty: bool,
    issue: Option<String>,
    can_delete: bool,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Item {
    Group {
        name: String,
        visible: bool,
        icon: String,
    },
    Component {
        name: String,
        code: Option<f64>,
        handler: String,
        source: String,
        icon: Option<f64>,
        path: String,
    },
    Include {
        name: String,
    },
}

impl Item {
    fn name(&self) -> &str {
        match self {
            Self::Group { name, .. } | Self::Component { name, .. } | Self::Include { name } => {
                name
            }
        }
    }

    fn validate(&self) -> Result<(), &'static str> {
        if let Self::Component {
            handler,
            source,
            code,
            icon,
            ..
        } = self
        {
            if handler.trim().is_empty() || source.trim().is_empty() {
                return Err("Enter a handler and source.");
            }
            if !code.is_some_and(|n| {
                n.fract() == 0. && (f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&n)
            }) {
                return Err(
                    "Enter a whole number between −2147483648 and 2147483647 for the component code.",
                );
            }
            if !icon.is_some_and(|n| n.fract() == 0. && (0.0..=f64::from(u32::MAX)).contains(&n)) {
                return Err("Enter a whole number between 0 and 4294967295 for the icon index.");
            }
        }
        Ok(())
    }
}

#[derive(Deserialize, Serialize)]
struct Row {
    id: u64,
    #[serde(flatten)]
    item: Item,
}

#[derive(Deserialize, Serialize)]
struct Template {
    label: String,
    item: Item,
}

#[derive(Deserialize, Serialize)]
struct View {
    session: String,
    revision: u64,
    files: Vec<File>,
    active: Option<u64>,
    rows: Vec<Row>,
    templates: Vec<Template>,
    categories: Vec<String>,
    dirty: bool,
    r#macro: Option<Item>,
}

impl View {
    fn file(&self) -> Option<&File> {
        self.files.iter().find(|f| Some(f.id) == self.active)
    }
}

#[derive(Serialize, Clone)]
#[serde(tag = "op", rename_all = "camelCase")]
enum Change {
    AddGroup { item: Item },
    Add { parent: u64, item: Item },
    Replace { id: u64, item: Item },
    Duplicate { id: u64, name: String },
    Remove { id: u64 },
    Move { id: u64, up: bool },
}

#[derive(Serialize, Clone)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Request {
    Select { id: u64 },
    Create { name: String },
    Edit { change: Change },
    DeleteFile,
    Reset,
    Defaults,
    Browse,
    Save,
    Close,
}

impl Request {
    fn selection(&self, before: &View, after: &View) -> Option<u64> {
        let first = after.rows.first().map(|r| r.id);
        match self {
            Self::Edit { change } => match change {
                Change::Replace { id, .. } | Change::Move { id, .. } => Some(*id),
                Change::Remove { id } => before
                    .rows
                    .iter()
                    .position(|row| row.id == *id)
                    .and_then(|i| after.rows.get(i))
                    .or_else(|| after.rows.last())
                    .map(|r| r.id),
                _ => {
                    let existing = before
                        .rows
                        .iter()
                        .map(|row| row.id)
                        .collect::<std::collections::HashSet<_>>();
                    after
                        .rows
                        .iter()
                        .find(|row| !existing.contains(&row.id))
                        .map(|row| row.id)
                        .or(first)
                }
            },
            _ => first,
        }
    }
}

#[derive(Serialize)]
struct Confirmation {
    title: String,
    message: String,
    #[serde(skip)]
    request: Request,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum EditorEvent {
    Select { id: u64 },
    Create,
    DeleteFile,
    Reset,
    Defaults,
    AddGroup,
    Add,
    Duplicate,
    Remove,
    Move { up: bool },
    Pick { id: u64 },
    Icons { value: bool },
    Edit { item: Item },
    Name { value: String },
    Browse,
    Apply,
    Revert,
    Save,
    Cancel,
    Confirm,
    Dismiss,
    Response { view: Box<View> },
    Failure { message: String },
    Error { message: String },
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Panel {
    Create(String),
    Duplicate(String),
    Properties(String),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    view: View,
    selected: Option<u64>,
    editing: bool,
    show_icons: bool,
    panel: Panel,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EditorResponse<'a> {
    snapshot: &'a Snapshot,
    fields: Option<&'a Item>,
    locked: bool,
    status: &'static str,
    error: &'a str,
    confirmation: Option<&'a Confirmation>,
    request: Option<&'a Request>,
}

impl Snapshot {
    fn row(&self) -> Option<&Row> {
        self.view.rows.iter().find(|r| Some(r.id) == self.selected)
    }

    fn locked(&self) -> bool {
        self.view
            .file()
            .is_none_or(|f| f.installed || f.issue.is_some())
    }

    fn editable(&self) -> bool {
        !self.locked()
            && self
                .row()
                .is_some_and(|r| !matches!(r.item, Item::Include { .. }))
    }
}

// Synchronous transitions also serve events from the shared dialog and React slots.
#[wasm_bindgen]
pub struct ComponentBarSession {
    snapshot: Snapshot,
    draft: Option<Request>,
    pending: Option<Request>,
    confirmation: Option<Confirmation>,
    file_name: String,
    error: String,
}

#[wasm_bindgen]
impl ComponentBarSession {
    #[wasm_bindgen(constructor)]
    pub fn new(initial: &str) -> Result<Self, JsError> {
        let view: View = serde_json::from_str(initial)?;
        Ok(Self {
            snapshot: Snapshot {
                selected: view.rows.first().map(|row| row.id),
                view,
                editing: false,
                show_icons: true,
                panel: Panel::Properties(String::new()),
            },
            draft: None,
            pending: None,
            confirmation: None,
            file_name: String::new(),
            error: String::new(),
        })
    }

    pub fn dispatch(&mut self, event: Option<String>) -> Result<String, JsError> {
        if let Some(json) = event {
            self.handle(serde_json::from_str(&json)?);
        }
        self.snapshot.editing = self.draft.is_some();
        self.snapshot.panel = self.panel();
        let status = if self.snapshot.editing {
            "Apply or revert the current edit."
        } else if self.snapshot.view.dirty {
            "OK saves changes to all files."
        } else {
            ""
        };
        Ok(serde_json::to_string(&EditorResponse {
            snapshot: &self.snapshot,
            fields: self.fields(),
            locked: self.snapshot.locked(),
            status,
            error: &self.error,
            confirmation: self.confirmation.as_ref(),
            request: self.pending.as_ref(),
        })?)
    }
}

impl ComponentBarSession {
    fn fields(&self) -> Option<&Item> {
        match &self.draft {
            None => self.snapshot.row().map(|r| &r.item),
            Some(Request::Edit {
                change:
                    Change::Add { item, .. } | Change::AddGroup { item } | Change::Replace { item, .. },
            }) => Some(item),
            _ => None,
        }
    }

    fn panel(&self) -> Panel {
        let title = match &self.draft {
            Some(Request::Create { name }) => return Panel::Create(name.clone()),
            Some(Request::Edit {
                change: Change::Duplicate { name, .. },
            }) => return Panel::Duplicate(name.clone()),
            Some(Request::Edit {
                change: Change::Add { .. },
            }) => "New component",
            Some(Request::Edit {
                change: Change::AddGroup { .. },
            }) => "New group",
            _ if matches!(self.fields(), Some(Item::Group { .. })) => "Group properties",
            _ if matches!(self.fields(), Some(Item::Include { .. })) => "",
            _ => "Component properties",
        };
        Panel::Properties(title.into())
    }

    fn stage(&mut self, change: Change) {
        self.error.clear();
        self.draft = Some(Request::Edit { change });
    }

    fn edit(&mut self, item: Item) {
        match &mut self.draft {
            Some(Request::Edit {
                change: Change::Add { item: current, .. } | Change::AddGroup { item: current },
            }) => {
                *current = item;
                self.error.clear();
            }
            _ => {
                if let Some(id) = self.snapshot.selected {
                    self.stage(Change::Replace { id, item });
                }
            }
        }
    }

    fn apply(&mut self) {
        let Some(request) = &self.draft else { return };
        let name = match request {
            Request::Create { name }
            | Request::Edit {
                change: Change::Duplicate { name, .. },
            } => name.as_str(),
            _ => self.fields().map_or("", Item::name),
        };
        if name.trim().is_empty() {
            self.error = "Enter a name before applying.".into();
        } else if let Some(item) = self.fields()
            && let Err(reason) = item.validate()
        {
            self.error = reason.into();
        } else {
            self.send(request.clone());
        }
    }

    fn send(&mut self, request: Request) {
        self.error.clear();
        self.confirmation = None;
        self.pending = Some(request);
    }

    fn receive(&mut self, mut view: View) {
        let Some(request) = self.pending.take() else {
            return;
        };
        if matches!(request, Request::Browse) {
            if let Some(item) = view.r#macro.take() {
                self.edit(item);
            }
        } else {
            if matches!(request, Request::Create { .. }) {
                self.file_name.clear();
            }
            self.snapshot.selected = request.selection(&self.snapshot.view, &view);
            self.draft = None;
        }
        self.snapshot.view = view;
    }

    fn confirm(&mut self, title: String, message: String, request: Request) {
        self.confirmation = Some(Confirmation {
            title,
            message,
            request,
        });
    }

    fn remove(&mut self) {
        if self.draft.is_some() || !self.snapshot.editable() {
            return;
        }
        if let Some(row) = self.snapshot.row() {
            let (kind, tail) = match row.item {
                Item::Group { .. } => ("group", "and its components from this file?"),
                _ => ("component", "from this group?"),
            };
            self.confirm(
                format!("Delete {kind}?"),
                format!("Remove “{}” {tail}", row.item.name()),
                Request::Edit {
                    change: Change::Remove { id: row.id },
                },
            );
        }
    }

    fn add_component(&mut self) {
        if let Some(parent) = self.snapshot.selected {
            let item = self.snapshot.view.templates.first().map_or_else(
                || Item::Component {
                    name: "Macro".into(),
                    code: Some(57.),
                    handler: "TMacroHandler".into(),
                    source: r"$TINA\MACROLIB\Example.tsm".into(),
                    icon: Some(0.),
                    path: String::new(),
                },
                |template| template.item.clone(),
            );
            self.stage(Change::Add { parent, item });
        }
    }

    fn handle(&mut self, event: EditorEvent) {
        match event {
            EditorEvent::Response { view } => self.receive(*view),
            EditorEvent::Failure { message } => {
                self.pending = None;
                self.error = message;
            }
            EditorEvent::Error { message } => self.error = message,
            _ if self.pending.is_some() => (),
            EditorEvent::Confirm => {
                if let Some(c) = self.confirmation.take() {
                    self.send(c.request);
                }
            }
            EditorEvent::Dismiss => self.confirmation = None,
            EditorEvent::Cancel => {
                if self.draft.is_some() || self.snapshot.view.dirty {
                    self.confirm(
                        "Discard changes?".into(),
                        "Discard all unsaved changes in this editor?".into(),
                        Request::Close,
                    );
                } else {
                    self.send(Request::Close);
                }
            }
            EditorEvent::Save => self.send(Request::Save),
            EditorEvent::Browse => self.send(Request::Browse),
            EditorEvent::Select { id } => self.send(Request::Select { id }),
            EditorEvent::Create => {
                self.error.clear();
                self.draft = Some(Request::Create {
                    name: self.file_name.clone(),
                });
            }
            EditorEvent::DeleteFile | EditorEvent::Reset | EditorEvent::Defaults => {
                let Some(file) = self.snapshot.view.file() else {
                    return;
                };
                let name = &file.name;
                match event {
                    EditorEvent::DeleteFile=>self.confirm("Delete file?".into(),format!("Delete “{name}” when you click OK?"),Request::DeleteFile),
                    EditorEvent::Reset=>self.confirm("Reset file?".into(),format!("Discard staged changes to “{name}” and reload the file?"),Request::Reset),
                    _=>self.confirm("Restore defaults?".into(),format!("Replace the contents of “{name}” with COMPREGY.bak? OK saves the change."),Request::Defaults),
                }
            }
            EditorEvent::Pick { id } => {
                self.snapshot.selected = Some(id);
                self.error.clear();
            }
            EditorEvent::Icons { value } => self.snapshot.show_icons = value,
            EditorEvent::AddGroup => self.stage(Change::AddGroup {
                item: Item::Group {
                    name: String::new(),
                    visible: true,
                    icon: String::new(),
                },
            }),
            EditorEvent::Add => self.add_component(),
            EditorEvent::Duplicate => {
                if let Some(row) = self.snapshot.row() {
                    self.stage(Change::Duplicate {
                        id: row.id,
                        name: format!("{}_copy", row.item.name()),
                    });
                }
            }
            EditorEvent::Move { up } => {
                if let Some(id) = self.snapshot.selected {
                    self.send(Request::Edit {
                        change: Change::Move { id, up },
                    });
                }
            }
            EditorEvent::Remove => self.remove(),
            EditorEvent::Edit { item } => self.edit(item),
            EditorEvent::Name { value } => {
                self.error.clear();
                match &mut self.draft {
                    Some(Request::Create { name }) => {
                        self.file_name.clone_from(&value);
                        *name = value;
                    }
                    Some(Request::Edit {
                        change: Change::Duplicate { name, .. },
                    }) => *name = value,
                    _ => (),
                }
            }
            EditorEvent::Revert => {
                self.error.clear();
                self.draft = None;
            }
            EditorEvent::Apply => self.apply(),
        }
    }
}

fn render(s: &Snapshot, send: Callback<EditorEvent>) -> Element {
    let file = s.view.file();
    let active = s.view.active;
    let disabled = s.editing || !s.editable();
    let note = match file {
        None => "No registry files found.",
        Some(f) if f.issue.is_some() => "Registry unavailable.",
        _ => "No groups in this file.",
    };
    rsx! {
        div {class:"bar-files",
            div {role:"tablist",aria_label:"Registry files",
                for entry in &s.view.files {
                    {
                        let id=entry.id;
                        rsx! {
                            button {
                                key:"{id}",
                                r#type:"button",
                                role:"tab",
                                disabled:s.editing,
                                aria_selected:active==Some(id),
                                title:if entry.installed {"Installed · Read-only"} else {"Private catalogue"},
                                onclick:move |_| if active!=Some(id){send.call(EditorEvent::Select{id});},
                                "{entry.name}"
                                if entry.dirty {span {aria_label:"Unsaved changes"," •"}}
                            }
                        }
                    }
                }
            }
            button {
                r#type:"button",
                disabled:s.editing,
                class:"bar-new-file",
                onclick:move |_|send.call(EditorEvent::Create),
                "New file"
            }
            button {
                r#type:"button",
                disabled:s.editing || file.is_none_or(|f|!f.can_delete || f.installed),
                onclick:move |_|send.call(EditorEvent::DeleteFile),
                "Delete file"
            }
        }
        {toolbar(s,send)}
        div {class:"bar-layout",
            section {class:"bar-navigation",
                div {class:"bar-caption",
                    h3 {"Component bar"}
                    label {class:"dialog-check",
                        input {
                            r#type:"checkbox",
                            checked:s.show_icons,
                            onchange:move |event|send.call(EditorEvent::Icons{value:event.checked()}),
                        }
                        "Show icons"
                    }
                }
                if s.view.rows.is_empty() {p {class:"bar-note","{note}"}}
                else {div {"data-rsx-slot":"tree"}}
                div {class:"bar-moves",
                    for up in [true,false] {
                        button {
                            r#type:"button",
                            disabled,
                            onclick:move |_|send.call(EditorEvent::Move{up}),
                            if up {"Move up"} else {"Move down"}
                        }
                    }
                }
            }
            {inspector(s,send)}
        }
    }
}

fn toolbar(s: &Snapshot, send: Callback<EditorEvent>) -> Element {
    let locked = s.editing || s.locked();
    let disabled = s.editing || !s.editable();
    let component = s
        .row()
        .is_some_and(|r| matches!(r.item, Item::Component { .. }));
    rsx! {
        div {class:"bar-toolbar",role:"group",aria_label:"Registry tools",
            button {
                r#type:"button",
                disabled:locked,
                onclick:move |_|send.call(EditorEvent::AddGroup),
                span {"data-rsx-slot":"open"}
                "Add group"
            }
            button {
                r#type:"button",
                disabled,
                title:"Shift-click to duplicate a component",
                onclick:move |event|send.call(if component && event.modifiers().contains(Modifiers::SHIFT) {EditorEvent::Duplicate} else {EditorEvent::Add}),
                span {"data-rsx-slot":"circuit"}
                "Add component"
            }
            button {
                r#type:"button",
                disabled:disabled || !component,
                onclick:move |_|send.call(EditorEvent::Duplicate),
                span {"data-rsx-slot":"copy"}
                "Duplicate"
            }
            button {
                r#type:"button",
                disabled,
                onclick:move |_|send.call(EditorEvent::Remove),
                "Delete"
            }
            span {class:"toolbar-spacer"}
            button {
                r#type:"button",
                disabled:s.editing || s.view.file().is_none_or(|f|f.installed),
                onclick:move |_|send.call(EditorEvent::Reset),
                "Reset"
            }
            button {
                r#type:"button",
                disabled:locked,
                title:"Load COMPREGY.bak into this private file",
                onclick:move |_|send.call(EditorEvent::Defaults),
                "Default"
            }
        }
    }
}

fn inspector(s: &Snapshot, send: Callback<EditorEvent>) -> Element {
    let file = s.view.file();
    let installed = file.is_some_and(|f| f.installed);
    let issue = file.and_then(|f| f.issue.as_deref());
    let create = matches!(s.panel, Panel::Create(_));
    rsx! {
        section {class:"bar-inspector",
            match &s.panel {
                Panel::Create(name)|Panel::Duplicate(name)=>rsx! {
                    if create {
                        h3 {"New private file"}
                        p {class:"bar-note","Create a .tcr file in your user catalogue. Shared and installation folders are read-only."}
                    } else {h3 {"Duplicate component"}}
                    label {
                        if create {"File name"} else {"New component ID"}
                        input {
                            placeholder:create.then_some("Workshop.tcr"),
                            value:"{name}",
                            onmounted:move |event|async move {let _=event.set_focus(true).await;},
                            oninput:move |event|send.call(EditorEvent::Name{value:event.value()}),
                        }
                    }
                },
                Panel::Properties(title)=>rsx! {
                    if installed {p {class:"bar-note","Installed registry · Read-only. Choose New file to create a private component bar."}}
                    if let Some(message)=issue {p {role:"alert",class:"bar-issue","{message}"}}
                    if s.editing || s.row().is_some() {
                        if !title.is_empty() {h3 {"{title}"}}
                        div {"data-rsx-slot":"fields"}
                    } else if issue.is_none() && !installed {
                        if file.is_some() {
                            h3 {"Create your first group"}
                            p {class:"bar-note","Choose Add group, then add a component to it."}
                        } else {
                            h3 {"Start a component bar"}
                            p {class:"bar-note","Choose New file to start a private registry."}
                        }
                    }
                },
            }
            if s.editing {
                div {class:"bar-apply",
                    button {
                        r#type:"button",
                        onclick:move |_|send.call(EditorEvent::Revert),
                        if create {"Close panel"} else {"Revert"}
                    }
                    button {
                        r#type:"button",
                        class:"primary",
                        onclick:move |_|send.call(EditorEvent::Apply),
                        if create {"Create file"} else {"Apply"}
                    }
                }
            }
        }
    }
}
