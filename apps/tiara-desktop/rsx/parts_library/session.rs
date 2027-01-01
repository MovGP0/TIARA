//! Library navigation, editor transactions and native request ownership.
//! Keep the large drawing itself in the adapter. Only its selection metadata
//! crosses the boundary, so pin edits do not recreate the preview or its effects.
use super::{Command, Library, Page, Row};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use wasm_bindgen::prelude::*;

const PAGE_SIZE: usize = 100;
const SAVED_ENTRY_START: u64 = 1_000_000;

#[derive(Default, Deserialize)]
struct Preferred {
    unit: Option<usize>,
    style: Option<usize>,
    footprint: Option<Value>,
}

#[derive(Deserialize)]
struct Change {
    name: String,
    id: Option<u64>,
}

#[derive(Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
enum LibraryEvent {
    Snapshot,
    Start,
    Command(Command),
    Load(u64),
    Assign(String),
    Unit(usize),
    Style(usize),
    Pin(String, usize),
    Focus(Option<String>),
    Busy(bool),
    Reveal {
        id: u64,
        preferred: Option<Preferred>,
        scope: Option<Library>,
    },
    Changed(Option<Change>),
    Applied {
        id: u64,
        path: Option<String>,
    },
    Close(Option<String>),
    Libraries(u32, Vec<Library>),
    Offset(u32, usize),
    Results(u32, Page),
    Detail {
        token: u32,
        units: Vec<(usize, Vec<usize>)>,
        model: String,
    },
    Imported(Option<u64>),
    Bound(Option<Value>),
    Checked(Option<Value>),
    Exported(Option<String>),
    Failed {
        request: RequestKind,
        token: Option<u32>,
        message: String,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum RequestKind {
    Libraries,
    Offset,
    Search,
    Detail,
    Add,
    Bind,
    Check,
    Export,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum NativeCommand {
    Libraries {
        token: u32,
    },
    Offset {
        token: u32,
        id: u64,
    },
    Search {
        token: u32,
        query: String,
        filter: String,
        offset: usize,
        delay: u32,
    },
    Detail {
        token: u32,
        id: u64,
    },
    Add {
        folder: bool,
        source: Option<u64>,
        variable: Option<String>,
    },
    Bind {
        id: u64,
        unit: usize,
        style: usize,
        name: String,
    },
    Check {
        id: u64,
    },
    Export {
        id: u64,
    },
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Dialog {
    Manual,
    Wizard,
    EditFootprint,
    Fpl {
        id: u64,
    },
    Editor {
        library: Library,
        selected: Option<Row>,
    },
    Export {
        library: Library,
    },
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    libraries: Vec<Library>,
    filter: String,
    query: String,
    offset: usize,
    page: Page,
    selected: Option<u64>,
    unit: usize,
    style: usize,
    choices: Vec<(String, usize)>,
    focus: Option<String>,
    model: Option<Value>,
    model_name: String,
    mapping: Option<Value>,
    instance: Option<u64>,
    footprint: Option<Value>,
    dialog: Option<Dialog>,
    exported: Option<String>,
    busy: bool,
    error: String,
}

impl Library {
    const fn contains(&self, id: u64) -> bool {
        id >= self.revision && id - self.revision < self.count as u64
    }

    fn format_label(&self) -> Option<&'static str> {
        match self.format.as_deref()? {
            "ddb" => Some("TINA DDB"),
            "tld" => Some("TINA TLD"),
            "schlib" => Some("Altium SchLib"),
            "intlib" => Some("Altium IntLib"),
            _ => None,
        }
    }

    fn label(&self) -> (&str, String) {
        (
            &self.name,
            self.format_label().map_or_else(
                || self.name.clone(),
                |format| format!("{} ({format})", self.name),
            ),
        )
    }
}

impl View {
    fn library(&self) -> Option<&Library> {
        self.libraries.iter().find(|item| {
            item.name == self.filter
                || self.filter.is_empty() && self.selected.is_some_and(|id| item.contains(id))
        })
    }

    fn change_style(&mut self, style: usize) {
        self.style = style;
        self.choices.clear();
        self.model = None;
        self.focus = None;
    }

    fn select_pin(&mut self, number: String, choice: usize) {
        if choice == 0 {
            self.choices.retain(|(pin, _)| pin != &number);
        } else if let Some((_, index)) = self.choices.iter_mut().find(|(pin, _)| pin == &number) {
            *index = choice;
        } else {
            self.choices.push((number, choice));
        }
    }

    fn begin(&mut self) {
        self.busy = true;
        self.error.clear();
    }

    fn edit(&mut self) {
        let Some(library) = self.library().cloned() else {
            return;
        };
        let selected = self
            .page
            .rows
            .iter()
            .find(|row| Some(row.id) == self.selected && row.library == library.name)
            .cloned();
        self.exported = None;
        self.dialog = Some(Dialog::Editor { library, selected });
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LibraryResponse<'a> {
    state: &'a View,
    library: Option<&'a Library>,
    labels: Vec<(&'a str, String)>,
    format: Option<&'static str>,
    stale: bool,
    request: Option<NativeCommand>,
}

enum Refresh {
    Initial,
    Changed(Option<Change>),
    Imported(u64),
    PartialFailure,
}

struct Reveal {
    id: u64,
    preferred: Preferred,
    filter: String,
    offset: usize,
}

#[derive(Default)]
#[wasm_bindgen]
pub struct PartsManagerSession {
    view: View,
    library_token: u32,
    search_token: u32,
    detail_token: u32,
    refresh: Option<Refresh>,
    reveal: Option<Reveal>,
    pending: Option<(u64, Preferred)>,
    units: Vec<(usize, Vec<usize>)>,
    import: Option<ImportMode>,
}

enum ImportMode {
    Folder,
    Variable,
    File,
}

#[wasm_bindgen]
impl PartsManagerSession {
    #[wasm_bindgen(constructor)]
    pub fn new(initial: &str) -> Result<Self, JsError> {
        let mut session = Self::default();
        session.view.unit = 1;
        session.view.style = 1;
        if let Some(library) = serde_json::from_str::<Option<Library>>(initial)? {
            session.view.filter.clone_from(&library.name);
            session.view.libraries.push(library);
        }
        Ok(session)
    }

    pub fn dispatch(&mut self, event: &str) -> Result<String, JsError> {
        let request = self.apply(serde_json::from_str(event)?);
        let library = self.view.library();
        let stale = matches!(&self.view.dialog,Some(Dialog::Export{library}) if !self.view.libraries.iter().any(|item|item.name==library.name && item.revision==library.revision));
        Ok(serde_json::to_string(&LibraryResponse {
            state: &self.view,
            library,
            labels: self.view.libraries.iter().map(Library::label).collect(),
            format: library.and_then(Library::format_label),
            stale,
            request,
        })?)
    }

    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const getters"
    )]
    pub fn current_search(&self, token: u32) -> bool {
        self.search_token == token
    }

    #[allow(
        clippy::missing_const_for_fn,
        reason = "wasm-bindgen cannot export const getters"
    )]
    pub fn current_detail(&self, token: u32) -> bool {
        self.detail_token == token
    }
}

impl PartsManagerSession {
    fn apply(&mut self, event: LibraryEvent) -> Option<NativeCommand> {
        use LibraryEvent as E;
        match event {
            E::Start => return Some(self.refresh(Refresh::Initial)),
            E::Command(command) => return self.command(command),
            E::Load(id) => return Some(self.add(false, Some(id), None)),
            E::Assign(name) => return Some(self.add(true, None, Some(name))),
            E::Unit(unit) => self.select_unit(unit, self.view.style),
            E::Style(style) => self.view.change_style(style),
            E::Pin(number, choice) => self.view.select_pin(number, choice),
            E::Focus(pin) => self.view.focus = pin,
            E::Busy(busy) => self.view.busy = busy,
            E::Reveal {
                id,
                preferred,
                scope,
            } => return Some(self.reveal(id, preferred.unwrap_or_default(), scope.as_ref())),
            E::Changed(change) => {
                self.view.dialog = None;
                self.view.begin();
                self.invalidate();
                return Some(self.refresh(Refresh::Changed(change)));
            }
            E::Applied { id, path } => {
                self.view.dialog = None;
                self.invalidate();
                let request = self.reveal(id, Preferred::default(), None);
                self.view.exported = path;
                return Some(request);
            }
            E::Close(path) => {
                if matches!(
                    self.view.dialog,
                    Some(Dialog::Export { .. } | Dialog::Fpl { .. })
                ) {
                    self.view.exported = path;
                }
                self.view.dialog = None;
            }
            E::Libraries(token, items) => return self.libraries(token, items),
            E::Offset(token, offset) if token == self.search_token => {
                return Some(self.locate(offset));
            }
            E::Results(token, page) if token == self.search_token => {
                self.view.page = page;
                if let Some(reveal) = self.reveal.take() {
                    self.view.filter = reveal.filter;
                    self.view.offset = reveal.offset;
                    self.view.query.clear();
                    return Some(self.open(reveal.id, reveal.preferred));
                }
            }
            E::Detail {
                token,
                units,
                model,
            } if token == self.detail_token => {
                if let Some((id, preferred)) = self.pending.take() {
                    self.units = units;
                    self.view.selected = Some(id);
                    self.view.model_name = model;
                    self.view.footprint = preferred.footprint;
                    self.select_unit(preferred.unit.unwrap_or(0), preferred.style.unwrap_or(0));
                    self.view.busy = false;
                }
            }
            E::Imported(first) => return self.imported(first),
            E::Bound(model) => {
                if model.is_some() {
                    self.view.model = model;
                }
                self.view.busy = false;
            }
            E::Checked(mapping) => {
                self.view.mapping = mapping;
                self.view.busy = false;
            }
            E::Exported(path) => {
                self.view.exported = path;
                self.view.busy = false;
            }
            E::Failed {
                request,
                token,
                message,
            } => return self.failed(&request, token, message),
            E::Snapshot | E::Offset(..) | E::Results(..) | E::Detail { .. } => {}
        }
        None
    }

    fn select_unit(&mut self, unit: usize, style: usize) {
        let choice = self
            .units
            .iter()
            .find(|(id, _)| *id == unit)
            .or_else(|| self.units.first());
        self.view.unit = choice.map_or(1, |(id, _)| *id);
        self.view.instance = None;
        let style = choice.map_or(1, |(_, options)| {
            if options.contains(&style) {
                style
            } else {
                options.first().copied().unwrap_or(1)
            }
        });
        self.view.change_style(style);
    }

    fn command(&mut self, command: Command) -> Option<NativeCommand> {
        match command {
            Command::Filter(filter) => {
                self.view.error.clear();
                self.view.filter = filter;
                self.view.page = Page::default();
                return Some(self.search(0));
            }
            Command::Query(query) => {
                self.view.query = query;
                return Some(self.search(0));
            }
            Command::Page(offset) => return Some(self.search(offset)),
            Command::ImportFile => return Some(self.add(false, None, None)),
            Command::ImportFolder => return Some(self.add(true, None, None)),
            Command::Manual => self.view.dialog = Some(Dialog::Manual),
            Command::Wizard => self.view.dialog = Some(Dialog::Wizard),
            Command::Edit => self.view.edit(),
            Command::Export => {
                self.view.error.clear();
                self.view.exported = None;
                self.view.dialog = self
                    .view
                    .library()
                    .cloned()
                    .map(|library| Dialog::Export { library });
            }
            Command::EditFootprint => self.view.dialog = Some(Dialog::EditFootprint),
            Command::Fpl => {
                self.view.error.clear();
                self.view.exported = None;
                self.view.dialog = Some(Dialog::Fpl {
                    id: self.view.selected?,
                });
            }
            Command::Open(id) => {
                self.view.exported = None;
                return Some(self.open(id, Preferred::default()));
            }
            Command::Package(value) => self.view.instance = value.parse().ok().filter(|id| *id > 0),
            Command::RemoveModel => self.view.model = None,
            Command::ModelName(name) => self.view.model_name = name,
            Command::ExportFootprint => {
                let id = self.view.selected?;
                self.view.begin();
                self.view.exported = None;
                return Some(NativeCommand::Export { id });
            }
            Command::Bind => {
                let id = self.view.selected?;
                self.view.begin();
                return Some(NativeCommand::Bind {
                    id,
                    unit: self.view.unit,
                    style: self.view.style,
                    name: self.view.model_name.clone(),
                });
            }
            Command::Check => {
                let id = self.view.selected?;
                self.view.begin();
                self.view.mapping = None;
                return Some(NativeCommand::Check { id });
            }
        }
        None
    }

    fn invalidate(&mut self) {
        self.detail_token += 1;
        self.pending = None;
        self.view.selected = None;
        self.search_token += 1;
        self.reveal = None;
        self.view.page = Page::default();
    }

    fn search(&mut self, offset: usize) -> NativeCommand {
        self.detail_token += 1;
        self.pending = None;
        self.view.selected = None;
        self.view.exported = None;
        self.view.offset = offset;
        self.search_token += 1;
        self.reveal = None;
        NativeCommand::Search {
            token: self.search_token,
            query: self.view.query.clone(),
            filter: self.view.filter.clone(),
            offset,
            delay: if self.view.query.is_empty() { 0 } else { 100 },
        }
    }

    fn open(&mut self, id: u64, preferred: Preferred) -> NativeCommand {
        self.view.mapping = None;
        self.view.error.clear();
        self.view.selected = None;
        self.detail_token += 1;
        self.pending = Some((id, preferred));
        NativeCommand::Detail {
            token: self.detail_token,
            id,
        }
    }

    fn reveal(&mut self, id: u64, preferred: Preferred, scope: Option<&Library>) -> NativeCommand {
        self.view.begin();
        self.view.exported = None;
        self.search_token += 1;
        self.reveal = Some(Reveal {
            id,
            preferred,
            offset: 0,
            filter: scope.map_or_else(String::new, |lib| lib.name.clone()),
        });
        if scope.is_none() && id >= SAVED_ENTRY_START {
            NativeCommand::Offset {
                token: self.search_token,
                id,
            }
        } else {
            self.locate(
                usize::try_from(id.saturating_sub(scope.map_or(0, |lib| lib.revision)))
                    .unwrap_or_default(),
            )
        }
    }

    fn locate(&mut self, position: usize) -> NativeCommand {
        let offset = position / PAGE_SIZE * PAGE_SIZE;
        let mut filter = String::new();
        if let Some(reveal) = &mut self.reveal {
            reveal.offset = offset;
            filter.clone_from(&reveal.filter);
        }
        NativeCommand::Search {
            token: self.search_token,
            query: String::new(),
            filter,
            offset,
            delay: 0,
        }
    }

    fn refresh(&mut self, reason: Refresh) -> NativeCommand {
        self.library_token += 1;
        self.refresh = Some(reason);
        NativeCommand::Libraries {
            token: self.library_token,
        }
    }

    fn libraries(&mut self, token: u32, items: Vec<Library>) -> Option<NativeCommand> {
        if token != self.library_token {
            return None;
        }
        self.view.libraries = items;
        match self.refresh.take()? {
            Refresh::Initial => None,
            Refresh::PartialFailure => Some(self.search(0)),
            Refresh::Imported(first) => {
                let scope = self
                    .view
                    .libraries
                    .iter()
                    .find(|item| item.contains(first))
                    .cloned();
                Some(self.reveal(first, Preferred::default(), scope.as_ref()))
            }
            Refresh::Changed(change) => {
                let scope = self
                    .view
                    .libraries
                    .iter()
                    .find(|item| Some(&item.name) == change.as_ref().map(|c| &c.name))
                    .cloned();
                if let (Some(id), Some(item)) = (change.and_then(|c| c.id), scope.as_ref()) {
                    return Some(self.reveal(id, Preferred::default(), Some(item)));
                }
                self.view.query.clear();
                self.view.filter = scope.map_or_else(String::new, |item| item.name);
                self.view.busy = false;
                Some(self.search(0))
            }
        }
    }

    fn add(
        &mut self,
        folder: bool,
        source: Option<u64>,
        variable: Option<String>,
    ) -> NativeCommand {
        self.view.begin();
        self.view.exported = None;
        self.import = Some(if variable.is_some() {
            ImportMode::Variable
        } else if folder {
            ImportMode::Folder
        } else {
            ImportMode::File
        });
        NativeCommand::Add {
            folder,
            source,
            variable,
        }
    }

    fn imported(&mut self, first: Option<u64>) -> Option<NativeCommand> {
        let mode = self.import.take();
        if let Some(first) = first {
            self.invalidate();
            return Some(self.refresh(Refresh::Imported(first)));
        }
        if let (Some(ImportMode::Variable), Some(id)) = (mode, self.view.selected) {
            return Some(self.open(id, Preferred::default()));
        }
        self.view.busy = false;
        None
    }

    fn failed(
        &mut self,
        request: &RequestKind,
        token: Option<u32>,
        message: String,
    ) -> Option<NativeCommand> {
        match request {
            RequestKind::Libraries if token != Some(self.library_token) => return None,
            RequestKind::Detail if token != Some(self.detail_token) => return None,
            RequestKind::Offset | RequestKind::Search if token != Some(self.search_token) => {
                return None;
            }
            RequestKind::Add if matches!(self.import.take(), Some(ImportMode::Folder)) => {
                // A failed folder import can still have replaced earlier entries.
                self.invalidate();
                self.view.filter.clear();
                self.view.busy = false;
                self.view.error = message;
                return Some(self.refresh(Refresh::PartialFailure));
            }
            RequestKind::Libraries if matches!(self.refresh, Some(Refresh::PartialFailure)) => {
                self.view.error.push(' ');
                self.view.error.push_str(&message);
                return Some(self.search(0));
            }
            RequestKind::Libraries if matches!(self.refresh, Some(Refresh::Initial)) => {
                self.view.error = message;
                return None;
            }
            _ => {}
        }
        self.view.error = message;
        self.view.busy = false;
        None
    }
}
