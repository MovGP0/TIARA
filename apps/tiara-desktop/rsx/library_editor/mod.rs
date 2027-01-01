use dioxus::prelude::*;
use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

const TEMPLATE: &str = r#"(symbol "NewComponent"
  (in_bom yes) (on_board yes)
  (property "Reference" "U" (at 0 3.81 0) (effects (font (size 1.27 1.27))))
  (property "Value" "NewComponent" (at 0 -3.81 0) (effects (font (size 1.27 1.27))))
  (symbol "NewComponent_0_1"
    (rectangle (start -2.54 2.54) (end 2.54 -2.54)
      (stroke (width 0.254) (type default)) (fill (type background))))
  (symbol "NewComponent_1_1"
    (pin passive line (at -5.08 0 0) (length 2.54)
      (name "A" (effects (font (size 1.27 1.27))))
      (number "1" (effects (font (size 1.27 1.27)))))
    (pin passive line (at 5.08 0 180) (length 2.54)
      (name "B" (effects (font (size 1.27 1.27))))
      (number "2" (effects (font (size 1.27 1.27)))))))"#;

#[derive(Serialize, Deserialize)]
struct Library {
    name: String,
    count: usize,
    revision: u64,
    edited: bool,
}
#[derive(Serialize, Deserialize)]
struct Row {
    id: u64,
    name: String,
}
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Eq)]
struct Field {
    name: String,
    value: String,
}
#[derive(Serialize, Deserialize, Clone, Default)]
struct Definition {
    text: String,
    fields: Vec<Field>,
}
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Properties,
    Source,
    New,
    Duplicate,
    Rename,
}
impl Mode {
    const fn adding(self) -> bool {
        matches!(self, Self::New | Self::Duplicate)
    }
    const fn label(self) -> &'static str {
        match self {
            Self::Rename => "Save name",
            Self::New | Self::Duplicate => "Add component",
            Self::Properties | Self::Source => "Save changes",
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Tab {
    index: usize,
    language: String,
}
#[derive(Deserialize)]
struct Initial {
    library: Library,
    selected: Option<Row>,
}
#[derive(Serialize, Deserialize)]
struct Draft {
    library: Library,
    symbol: Option<Row>,
    mode: Mode,
    name: String,
    definition: Definition,
    query: String,
    offset: u64,
    code: Option<Tab>,
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "type")]
enum EditorEvent {
    Search { query: String },
    Page { offset: u64 },
    Select { row: Row },
    Switch { mode: Mode },
    Rename { name: String },
    Text { text: String },
    FieldName { index: usize, name: String },
    FieldValue { index: usize, value: String },
    RemoveField { index: usize },
    AddField,
    Tab { code: Option<Tab> },
    Settings,
    Loaded { id: u64, definition: Definition },
    Failed { id: u64 },
    Remove,
    Delete,
    Cancel,
    Dismiss,
    Confirm,
    Save,
}

enum Pending {
    Leave,
    Switch(Mode, Option<Row>),
    Delete,
    Remove,
}

#[derive(Serialize)]
struct Confirmation {
    title: &'static str,
    label: &'static str,
    message: String,
}

#[derive(Serialize)]
#[serde(tag = "action", rename_all = "lowercase")]
enum EditCommand<'a> {
    Rename {
        name: &'a str,
    },
    Add {
        text: &'a str,
    },
    Delete {
        id: u64,
    },
    Replace {
        id: u64,
        text: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        fields: Option<&'a [Field]>,
    },
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum HostCommand<'a> {
    Close,
    ResetError,
    Settings,
    Remove,
    Apply { edit: EditCommand<'a> },
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
enum DefinitionState {
    Empty,
    Loading,
    Loaded,
}

#[derive(Serialize)]
struct EditorResponse<'a> {
    draft: &'a Draft,
    dirty: bool,
    disabled: bool,
    status: DefinitionState,
    label: &'static str,
    confirm: Option<Confirmation>,
    command: Option<HostCommand<'a>>,
}

#[wasm_bindgen]
pub struct LibraryEditorSession {
    draft: Draft,
    original: Option<Definition>,
    loading: bool,
    pending: Option<Pending>,
}

#[wasm_bindgen]
impl LibraryEditorSession {
    #[wasm_bindgen(constructor)]
    pub fn new(initial: &str) -> Result<Self, JsError> {
        let Initial { library, selected } = serde_json::from_str(initial)?;
        let offset = selected
            .as_ref()
            .map_or(0, |row| row.id.saturating_sub(library.revision) / 100 * 100);
        Ok(Self {
            loading: selected.is_some(),
            original: None,
            pending: None,
            draft: Draft {
                name: library.name.clone(),
                library,
                symbol: selected,
                mode: Mode::Properties,
                definition: Definition::default(),
                code: None,
                offset,
                query: String::new(),
            },
        })
    }

    pub fn dispatch(&mut self, input: &str) -> Result<String, JsError> {
        let event: Option<EditorEvent> = serde_json::from_str(input)?;
        let mut command = None;
        match event {
            Some(EditorEvent::Save) if !self.disabled() => {
                command = self.save().map(|edit| HostCommand::Apply { edit });
            }
            Some(EditorEvent::Confirm) => {
                if let Some(pending) = self.pending.take() {
                    command = self.accept(pending);
                }
            }
            Some(EditorEvent::Cancel) => command = self.leave(Pending::Leave),
            Some(EditorEvent::Switch { mode }) if self.draft.mode != mode => {
                command = self.leave(Pending::Switch(mode, None));
            }
            Some(EditorEvent::Select { row })
                if self.draft.mode != Mode::Properties
                    || self.draft.symbol.as_ref().is_none_or(|s| s.id != row.id) =>
            {
                command = self.leave(Pending::Switch(Mode::Properties, Some(row)));
            }
            Some(EditorEvent::Settings) => command = Some(HostCommand::Settings),
            Some(event) => self.update(event),
            None => {}
        }
        Ok(serde_json::to_string(&EditorResponse {
            draft: &self.draft,
            dirty: self.dirty(),
            disabled: self.disabled(),
            status: if self.loading {
                DefinitionState::Loading
            } else if self.original.is_some() {
                DefinitionState::Loaded
            } else {
                DefinitionState::Empty
            },
            label: self.draft.mode.label(),
            confirm: self.confirmation(),
            command,
        })?)
    }
}

impl LibraryEditorSession {
    fn dirty(&self) -> bool {
        let draft = &self.draft;
        match draft.mode {
            Mode::Rename => draft.name != draft.library.name,
            Mode::New => draft.definition.text != TEMPLATE,
            Mode::Properties => self
                .original
                .as_ref()
                .is_some_and(|d| draft.definition.fields != d.fields),
            Mode::Source | Mode::Duplicate => self
                .original
                .as_ref()
                .is_some_and(|d| draft.definition.text != d.text),
        }
    }
    fn disabled(&self) -> bool {
        let draft = &self.draft;
        self.loading
            || match draft.mode {
                Mode::Rename => draft.name.trim().is_empty() || !self.dirty(),
                Mode::Properties => {
                    !self.dirty()
                        || draft
                            .definition
                            .fields
                            .iter()
                            .any(|f| f.name.trim().is_empty())
                }
                mode => {
                    draft.definition.text.trim().is_empty() || (mode != Mode::New && !self.dirty())
                }
            }
    }
    fn save(&self) -> Option<EditCommand<'_>> {
        let draft = &self.draft;
        let text = &draft.definition.text;
        Some(match draft.mode {
            Mode::Rename => EditCommand::Rename { name: &draft.name },
            Mode::New | Mode::Duplicate => EditCommand::Add { text },
            Mode::Properties | Mode::Source => EditCommand::Replace {
                id: draft.symbol.as_ref()?.id,
                text,
                fields: (draft.mode == Mode::Properties).then_some(&draft.definition.fields),
            },
        })
    }
    fn leave(&mut self, pending: Pending) -> Option<HostCommand<'static>> {
        if self.dirty() {
            self.pending = Some(pending);
            None
        } else {
            self.accept(pending)
        }
    }
    fn accept(&mut self, pending: Pending) -> Option<HostCommand<'static>> {
        let draft = &mut self.draft;
        Some(match pending {
            Pending::Leave => HostCommand::Close,
            Pending::Delete => HostCommand::Apply {
                edit: EditCommand::Delete {
                    id: draft.symbol.as_ref()?.id,
                },
            },
            Pending::Remove => HostCommand::Remove,
            Pending::Switch(mode, row) => {
                if let Some(row) = row
                    && draft.symbol.as_ref().is_none_or(|s| s.id != row.id)
                {
                    draft.symbol = Some(row);
                    self.original = None;
                    self.loading = true;
                }
                draft.mode = mode;
                draft.code = None;
                draft.name.clone_from(&draft.library.name);
                draft.definition = if mode == Mode::New {
                    Definition {
                        text: TEMPLATE.into(),
                        fields: Vec::new(),
                    }
                } else {
                    self.original.clone().unwrap_or_default()
                };
                HostCommand::ResetError
            }
        })
    }
    fn confirmation(&self) -> Option<Confirmation> {
        let name = &self.draft.library.name;
        Some(match self.pending.as_ref()? {
            Pending::Leave | Pending::Switch(..) => Confirmation {
                title: "Discard changes?",
                label: "Discard changes",
                message: "Unsaved edits will be lost.".into(),
            },
            Pending::Delete => Confirmation {
                title: "Delete component",
                label: "Delete component",
                message: format!(
                    "Delete {} from {name}? Placed components stay unchanged.",
                    self.draft.symbol.as_ref()?.name
                ),
            },
            Pending::Remove => Confirmation {
                title: "Remove symbol library",
                label: "Remove library",
                message: format!(
                    "Remove all saved symbols and local edits in {name}? Export a copy first to keep edits. Source files and components already placed in drafts stay unchanged."
                ),
            },
        })
    }
    fn update(&mut self, event: EditorEvent) {
        let draft = &mut self.draft;
        let fields = &mut draft.definition.fields;
        match event {
            EditorEvent::Search { query } => {
                draft.query = query;
                draft.offset = 0;
            }
            EditorEvent::Page { offset } => draft.offset = offset,
            EditorEvent::Rename { name } => draft.name = name,
            EditorEvent::Text { text } => draft.definition.text = text,
            EditorEvent::FieldName { index, name } => {
                if let Some(field) = fields.get_mut(index) {
                    field.name = name;
                }
            }
            EditorEvent::FieldValue { index, value } => {
                if let Some(field) = fields.get_mut(index) {
                    field.value = value;
                }
            }
            EditorEvent::RemoveField { index } if index < fields.len() => {
                fields.remove(index);
            }
            EditorEvent::AddField => fields.push(Field::default()),
            EditorEvent::Tab { code } => draft.code = code,
            EditorEvent::Loaded { id, definition }
                if draft.symbol.as_ref().is_some_and(|s| s.id == id) =>
            {
                self.loading = false;
                draft.definition.clone_from(&definition);
                self.original = Some(definition);
            }
            EditorEvent::Failed { id } if draft.symbol.as_ref().is_some_and(|s| s.id == id) => {
                self.loading = false;
            }
            EditorEvent::Remove => self.pending = Some(Pending::Remove),
            EditorEvent::Delete => self.pending = Some(Pending::Delete),
            EditorEvent::Dismiss => self.pending = None,
            _ => {}
        }
    }
}

#[derive(Deserialize)]
struct Page {
    rows: Vec<Row>,
    total: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Snapshot {
    panel: String,
    draft: Draft,
    dirty: bool,
    status: DefinitionState,
    page: Option<Page>,
    search_error: String,
    languages: Vec<Option<String>>,
}

crate::instrument_view!(LibraryEditorView, Snapshot, EditorEvent, render);

fn render(view: &Snapshot, send: Callback<EditorEvent>) -> Element {
    let draft = &view.draft;
    let library = &draft.library;
    let code = draft.code.as_ref();
    let active = code.map(|tab| tab.index);
    let sources: Vec<_> = view
        .languages
        .iter()
        .enumerate()
        .filter_map(|(index, language)| {
            // A custom declaration may be temporarily incomplete while typing.
            let language = code
                .filter(|tab| tab.index == index)
                .map(|tab| &tab.language)
                .or(language.as_ref())?;
            let name = draft.definition.fields.get(index)?.name.trim();
            Some((
                index,
                language,
                if name.is_empty() {
                    language.to_uppercase()
                } else {
                    name.into()
                },
            ))
        })
        .collect();
    let tabs = draft.mode == Mode::Properties && !sources.is_empty();
    let panel = &view.panel;
    let label = active.map_or_else(|| "fields".into(), |index| index.to_string());
    rsx! {
        if tabs {
            div {class:"library-tabs",
                div {
                    role:"tablist",
                    aria_label:"Component editor",
                    button {
                        r#type:"button",
                        role:"tab",
                        id:"{panel}-fields",
                        aria_selected:active.is_none().to_string(),
                        aria_controls:"{panel}",
                        tabindex:if active.is_some(){"-1"}else{"0"},
                        onclick:move |_|send.call(EditorEvent::Tab{code:None}),
                        "Component"
                    }
                    for (index,language,name) in sources {
                        {
                            let language=language.clone();
                            rsx!{
                                button {
                                    key:"{index}",
                                    r#type:"button",
                                    role:"tab",
                                    id:"{panel}-{index}",
                                    aria_controls:"{panel}",
                                    aria_selected:(active==Some(index)).to_string(),
                                    tabindex:if active==Some(index){"0"}else{"-1"},
                                    title:"Edit {name} in a full-window tab",
                                    onclick:move |_|send.call(EditorEvent::Tab{code:Some(Tab{index,language:language.clone()})}),
                                    "{name}"
                                }
                            }
                        }
                    }
                }
                if active.is_some() {
                    button {
                        r#type:"button",
                        title:"Editor settings (Ctrl+,)",
                        onclick:move |_|send.call(EditorEvent::Settings),
                        "Settings"
                    }
                }
            }
        }
        div {
            id:"{panel}",
            role:tabs.then_some("tabpanel"),
            aria_labelledby:tabs.then(||format!("{panel}-{label}")),
            div {"data-rsx-slot":"code"}
            div {hidden:active.is_some(),
                {actions(view,send)}
                p {class:"parts-hint",
                    if library.edited {"Locally edited library."} else {"Changes are saved on this computer."}
                    " Export a KiCad copy to keep your edits before removing or reimporting a library."
                }
                div {class:"parts-grid",
                    {symbols(view,send)}
                    section {{editor(view,send)}}
                }
            }
        }
    }
}

fn actions(view: &Snapshot, send: Callback<EditorEvent>) -> Element {
    let library = &view.draft.library;
    rsx! {
        div {class:"parts-actions",
            strong {
                "{library.name} · {library.count} component"
                if library.count!=1 {"s"}
            }
            button {
                r#type:"button",
                disabled:view.status == DefinitionState::Loading,
                onclick:move |_|send.call(EditorEvent::Switch{mode:Mode::New}),
                "New component"
            }
            button {
                r#type:"button",
                disabled:view.status == DefinitionState::Loading,
                onclick:move |_|send.call(EditorEvent::Switch{mode:Mode::Rename}),
                "Rename library"
            }
            button {
                r#type:"button",
                disabled:view.dirty,
                onclick:move |_|send.call(EditorEvent::Remove),
                "Remove library…"
            }
        }
    }
}

fn symbols(view: &Snapshot, send: Callback<EditorEvent>) -> Element {
    let draft = &view.draft;
    let offset = draft.offset;
    let selected = draft
        .symbol
        .as_ref()
        .filter(|_| matches!(draft.mode, Mode::Properties | Mode::Source))
        .map(|row| row.id);
    rsx! {
        div {class:"parts-index",
            input {
                r#type:"search",
                aria_label:"Find library component",
                placeholder:"Find a component…",
                maxlength:"200",
                value:"{draft.query}",
                oninput:move |event|send.call(EditorEvent::Search{query:event.value()}),
                onkeydown:move |event|if event.key()==Key::Enter {event.prevent_default();},
            }
            nav {aria_label:"Library components",
                if !view.search_error.is_empty() {p {role:"alert","{view.search_error}"}}
                else if let Some(page)=&view.page {
                    if page.total==0 {p {"No matching components."}}
                    for row in &page.rows {
                        {
                            let id=row.id;
                            let name=row.name.clone();
                            rsx!{
                                button {
                                    key:"{id}",
                                    r#type:"button",
                                    aria_pressed:(selected==Some(id)).to_string(),
                                    onclick:move |_|send.call(EditorEvent::Select{row:Row{id,name:name.clone()}}),
                                    "{row.name}"
                                }
                            }
                        }
                    }
                } else {p {"Searching…"}}
            }
            div {class:"parts-actions",
                button {
                    r#type:"button",
                    aria_label:"Previous library components",
                    disabled:offset==0,
                    onclick:move |_|send.call(EditorEvent::Page{offset:offset.saturating_sub(100)}),
                    "‹"
                }
                span {
                    if let Some(page)=view.page.as_ref().filter(|p|p.total>0) {
                        "{offset+1}–{offset+page.rows.len() as u64} of {page.total}"
                    }
                }
                button {
                    r#type:"button",
                    aria_label:"Next library components",
                    disabled:view.page.as_ref().is_none_or(|page|offset+100>=page.total),
                    onclick:move |_|send.call(EditorEvent::Page{offset:offset+100}),
                    "›"
                }
            }
        }
    }
}

fn editor(view: &Snapshot, send: Callback<EditorEvent>) -> Element {
    let draft = &view.draft;
    let mode = draft.mode;
    let name = draft.symbol.as_ref().map_or("", |s| s.name.as_str());
    let last = draft.library.count <= 1;
    rsx! {
        if mode==Mode::Rename {
            label {"Library name "
                input {
                    value:"{draft.name}",
                    oninput:move |event|send.call(EditorEvent::Rename{name:event.value()}),
                }
            }
        } else if view.status == DefinitionState::Loading {p {role:"status","Loading definition…"}}
        else if !mode.adding() && view.status == DefinitionState::Empty {
            p {"Select a component to edit its properties or KiCad source, or choose New component."}
        } else {
            h3 {
                if mode==Mode::New {"New component"}
                else if mode==Mode::Duplicate {"Duplicate {name}"}
                else {"{name}"}
            }
            if !mode.adding() {
                div {class:"parts-actions",
                    button {
                        r#type:"button",
                        aria_pressed:(mode==Mode::Properties).to_string(),
                        onclick:move |_|send.call(EditorEvent::Switch{mode:Mode::Properties}),
                        "Properties"
                    }
                    button {
                        r#type:"button",
                        aria_pressed:(mode==Mode::Source).to_string(),
                        onclick:move |_|send.call(EditorEvent::Switch{mode:Mode::Source}),
                        "KiCad source"
                    }
                    button {
                        r#type:"button",
                        onclick:move |_|send.call(EditorEvent::Switch{mode:Mode::Duplicate}),
                        "Duplicate"
                    }
                    button {
                        r#type:"button",
                        disabled:view.dirty || last,
                        title:last.then_some("Remove the library to delete its last component."),
                        onclick:move |_|send.call(EditorEvent::Delete),
                        "Delete…"
                    }
                }
            }
            if mode==Mode::Properties {{properties(&draft.definition.fields,send)}}
            else {
                p {
                    if mode.adding() {"Choose a unique name. Update the outer symbol name, nested unit names and Value property to match."}
                    else {"Edit one complete KiCad symbol. Renaming a symbol may affect other components that inherit from it."}
                }
                textarea {
                    class:"symbol-source",
                    aria_label:"KiCad definition",
                    spellcheck:"false",
                    value:"{draft.definition.text}",
                    oninput:move |event|send.call(EditorEvent::Text{text:event.value()}),
                }
            }
        }
    }
}

fn properties(fields: &[Field], send: Callback<EditorEvent>) -> Element {
    rsx! {
        p {"Only properties defined on this component are listed. Use KiCad source to edit the drawing, pins or inheritance."}
        div {class:"symbol-fields",
            strong {"Property"}
            strong {"Value"}
            span {}
            for (index,field) in fields.iter().enumerate() {
                div {key:"{index}",
                    input {
                        aria_label:"Property name {index+1}",
                        value:"{field.name}",
                        oninput:move |event|send.call(EditorEvent::FieldName{index,name:event.value()}),
                    }
                    span {"data-rsx-slot":"field{index}"}
                    button {
                        r#type:"button",
                        aria_label:"Remove property {index+1}",
                        onclick:move |_|send.call(EditorEvent::RemoveField{index}),
                        "×"
                    }
                }
            }
        }
        button {
            r#type:"button",
            onclick:move |_|send.call(EditorEvent::AddField),
            "Add property"
        }
    }
}
