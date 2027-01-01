mod view;

use super::Id;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use wasm_bindgen::prelude::*;

const PAGE: usize = 20;

#[derive(Clone, Deserialize, Serialize)]
struct Item {
    id: String,
    name: String,
    format: String,
    parts: usize,
    wires: usize,
}

#[derive(Default, Deserialize)]
struct Sheet {
    visible: bool,
    native: bool,
    editable: bool,
    owner: Option<String>,
    editing: Option<Item>,
    format: String,
    parts: Vec<Id>,
    wires: Vec<Id>,
    selected: BTreeSet<Id>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
enum Operation {
    Create,
    Rename,
    Remove,
    Replace,
    SaveChanges,
}

#[derive(Clone, Serialize, Deserialize)]
struct Draft {
    operation: Operation,
    id: String,
    name: String,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum TemplateEvent {
    Search { query: String },
    Page { page: usize },
    Begin { operation: Operation, id: String },
    Name { name: String },
    Submit,
    Cancel,
    Edit { id: String },
    Place { id: String },
    Retry,
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum HostEvent {
    Sheet {
        sheet: Sheet,
    },
    Completed {
        token: u32,
        templates: Vec<Item>,
        updated: Option<Item>,
    },
    Edited {
        token: u32,
    },
    Failed {
        token: u32,
        error: String,
    },
    Input {
        event: TemplateEvent,
    },
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Request {
    List,
    Create { owner: String, name: String },
    Replace { owner: String, id: String },
    Remove { id: String },
    Rename { id: String, name: String },
    SaveChanges { owner: String, id: String },
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum TemplateCommand {
    Request { token: u32, action: Request },
    Edit { token: u32, item: Item },
    Place { id: String },
    Saved { item: Item },
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Access {
    can_edit: bool,
    can_save: bool,
    can_save_edits: bool,
}

#[derive(Serialize, Deserialize)]
struct View {
    items: Vec<Item>,
    editing: Option<Item>,
    access: Access,
    stale: bool,
    busy: bool,
    loaded: bool,
    format: String,
    capture: String,
    selection: String,
    whole: String,
    error: String,
    dialog: Option<Draft>,
    search: String,
    start: usize,
    matches: usize,
}

#[derive(Serialize)]
struct Response {
    view: View,
    command: Option<TemplateCommand>,
}

#[derive(Default)]
enum Pending {
    #[default]
    Idle,
    Load,
    Edit,
    Save,
    Locate(String),
}

#[wasm_bindgen]
#[derive(Default)]
pub struct TemplateSession {
    sheet: Sheet,
    items: Vec<Item>,
    loaded: bool,
    search: String,
    page: usize,
    error: String,
    dialog: Option<Draft>,
    token: u32,
    pending: Pending,
}

#[wasm_bindgen]
impl TemplateSession {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self::default()
    }

    pub fn dispatch(&mut self, input: &str) -> Result<String, JsError> {
        let command = self.receive(serde_json::from_str(input)?);
        Ok(serde_json::to_string(&Response {
            view: self.view(),
            command,
        })?)
    }
}

fn counts(parts: usize, wires: usize) -> String {
    let components = if parts == 1 {
        "component"
    } else {
        "components"
    };
    let connections = if wires == 1 { "wire" } else { "wires" };
    format!("{parts} {components} · {wires} {connections}")
}

impl Sheet {
    fn editing_id(&self) -> Option<&str> {
        self.editing.as_ref().map(|item| item.id.as_str())
    }

    fn selected(&self, ids: &[Id]) -> usize {
        ids.iter().filter(|id| self.selected.contains(*id)).count()
    }
}

impl TemplateSession {
    const fn busy(&self) -> bool {
        !matches!(self.pending, Pending::Idle)
    }

    fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|item| item.id == id)
    }

    fn stale(&self) -> bool {
        self.loaded
            && self
                .sheet
                .editing_id()
                .is_some_and(|id| self.item(id).is_none())
    }

    fn access(&self) -> Access {
        let sheet = &self.sheet;
        let can_edit =
            sheet.editable && sheet.owner.as_ref().is_some_and(|s| !s.is_empty()) && !self.busy();
        Access {
            can_edit,
            can_save: can_edit && sheet.selected(&sheet.parts) >= 2,
            can_save_edits: can_edit
                && self.loaded
                && !self.stale()
                && sheet.parts.len() >= 2
                && sheet
                    .editing
                    .as_ref()
                    .is_some_and(|item| item.format == sheet.format),
        }
    }

    fn view(&self) -> View {
        let sheet = &self.sheet;
        let query = self.search.to_lowercase();
        let terms: Vec<_> = query.split_whitespace().collect();
        let matches: Vec<_> = self
            .items
            .iter()
            .filter(|item| {
                if terms.is_empty() {
                    return true;
                }
                let text = format!("{} {}", item.name.to_lowercase(), item.format);
                terms.iter().all(|term| text.contains(*term))
            })
            .collect();
        let start = self.page.min(matches.len().saturating_sub(1) / PAGE) * PAGE;
        let parts = sheet.selected(&sheet.parts);
        let selection = counts(parts, sheet.selected(&sheet.wires));
        let capture = if !sheet.native {
            "Open TIARA on desktop to manage templates.".to_owned()
        } else if parts < 2 {
            "Select at least two components and their wiring on the sheet.".to_owned()
        } else {
            format!("Selected · {selection}")
        };
        View {
            items: if self.loaded && sheet.visible {
                matches
                    .iter()
                    .skip(start)
                    .take(PAGE)
                    .copied()
                    .cloned()
                    .collect()
            } else {
                Vec::new()
            },
            editing: sheet.editing.clone(),
            access: self.access(),
            stale: self.stale(),
            busy: self.busy(),
            loaded: self.loaded,
            format: sheet.format.clone(),
            capture,
            selection,
            whole: counts(sheet.parts.len(), sheet.wires.len()),
            error: self.error.clone(),
            dialog: self.dialog.clone(),
            search: self.search.clone(),
            start,
            matches: matches.len(),
        }
    }

    fn start(&mut self, pending: Pending) -> u32 {
        self.pending = pending;
        self.token = self.token.wrapping_add(1);
        self.error.clear();
        self.token
    }

    fn request(&mut self, action: Request) -> TemplateCommand {
        let pending = match &action {
            Request::Create { name, .. } | Request::Rename { name, .. } => {
                Pending::Locate(name.clone())
            }
            Request::SaveChanges { .. } => Pending::Save,
            _ => Pending::Load,
        };
        TemplateCommand::Request {
            token: self.start(pending),
            action,
        }
    }

    fn receive(&mut self, event: HostEvent) -> Option<TemplateCommand> {
        match event {
            HostEvent::Sheet { sheet } => {
                if self.sheet.owner != sheet.owner || self.sheet.editing_id() != sheet.editing_id()
                {
                    self.dialog = None;
                }
                let reload = sheet.visible && sheet.native && !self.sheet.visible;
                self.sheet = sheet;
                if !self.sheet.visible {
                    self.loaded = false;
                }
                if reload {
                    return Some(self.request(Request::List));
                }
            }
            HostEvent::Input { event } => return self.input(event),
            HostEvent::Completed {
                token,
                templates,
                updated,
            } if token == self.token => {
                self.items = templates;
                self.loaded = self.sheet.visible;
                match std::mem::take(&mut self.pending) {
                    Pending::Locate(name) => {
                        self.search.clear();
                        self.page = self
                            .items
                            .iter()
                            .position(|item| item.name == name)
                            .unwrap_or_default()
                            / PAGE;
                    }
                    Pending::Save => {
                        let Some(item) = updated else {
                            "Error: The new template revision could not be verified. Reload the templates.".clone_into(&mut self.error);
                            return None;
                        };
                        self.dialog = None;
                        return Some(TemplateCommand::Saved { item });
                    }
                    _ => {}
                }
                self.dialog = None;
            }
            HostEvent::Edited { token } if token == self.token => self.pending = Pending::Idle,
            HostEvent::Failed { token, error } if token == self.token => {
                self.pending = Pending::Idle;
                self.error = error;
            }
            _ => {}
        }
        None
    }

    fn input(&mut self, event: TemplateEvent) -> Option<TemplateCommand> {
        match event {
            TemplateEvent::Search { query } => {
                self.search = query;
                self.page = 0;
            }
            TemplateEvent::Page { page } => self.page = page,
            _ if self.busy() => return None,
            TemplateEvent::Retry => return Some(self.request(Request::List)),
            TemplateEvent::Edit { id } if self.access().can_edit => {
                let item = self.item(&id)?.clone();
                return Some(TemplateCommand::Edit {
                    token: self.start(Pending::Edit),
                    item,
                });
            }
            TemplateEvent::Place { id }
                if self.access().can_edit && self.item(&id)?.format == self.sheet.format =>
            {
                return Some(TemplateCommand::Place { id });
            }
            TemplateEvent::Begin { operation, id } => {
                let name = match operation {
                    Operation::Create => String::new(),
                    _ => self.item(&id)?.name.clone(),
                };
                self.error.clear();
                self.dialog = Some(Draft {
                    operation,
                    id,
                    name,
                });
            }
            TemplateEvent::Cancel => {
                self.error.clear();
                self.dialog = None;
            }
            TemplateEvent::Name { name } => self.dialog.as_mut()?.name = name,
            TemplateEvent::Submit => return Some(self.request(self.action()?)),
            _ => {}
        }
        None
    }

    fn action(&self) -> Option<Request> {
        let draft = self.dialog.as_ref()?;
        let name = draft.name.trim().to_owned();
        if name.is_empty() {
            return None;
        }
        let id = draft.id.clone();
        let owner = self.sheet.owner.clone();
        let access = self.access();
        Some(match draft.operation {
            Operation::Create if access.can_save => Request::Create {
                owner: owner?,
                name,
            },
            Operation::Replace if access.can_save => Request::Replace { owner: owner?, id },
            Operation::SaveChanges
                if access.can_save_edits && self.sheet.editing_id() == Some(id.as_str()) =>
            {
                Request::SaveChanges { owner: owner?, id }
            }
            Operation::Remove => Request::Remove { id },
            Operation::Rename => Request::Rename { id, name },
            _ => return None,
        })
    }
}
