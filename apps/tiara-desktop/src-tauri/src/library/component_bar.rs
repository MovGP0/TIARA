//! Modal Component Bar Editor (mnComponentRackEditorClick, 01c8f170).
//! The webview can edit a private draft by ID. Only OK publishes files and
//! replaces the inventory. No filesystem paths are accepted from the webview.
use super::ComponentLibrary;
use crate::{LibraryReload, Workspace};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use tiara_circuit::component_registry::edit::{Change, Document, Item, Row};

mod bindings;
mod files;
mod publication;
#[cfg(test)]
mod tests;

static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Default)]
pub struct Store(Option<Session>);

struct Session {
    token: String,
    revision: u32,
    owner: String,
    inventory: String,
    original: files::Files,
    tabs: Vec<Tab>,
    active: Option<usize>,
    next_id: usize,
}

struct Tab {
    id: usize,
    name: String,
    installed: bool,
    document: Result<Document, String>,
    dirty: bool,
}

#[derive(Deserialize)]
pub struct Request {
    session: Option<String>,
    revision: Option<u32>,
    #[serde(flatten)]
    action: Action,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Action {
    Open,
    Select { id: usize },
    Create { name: String },
    DeleteFile,
    Reset,
    Defaults,
    Edit { change: Change },
    Browse,
    Save,
    Close,
}

#[derive(Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Reply {
    Dialog { view: Box<View> },
    Saved { reload: Box<LibraryReload> },
    Closed,
}

#[derive(Serialize)]
pub struct View {
    session: String,
    revision: u32,
    files: Vec<FileInfo>,
    active: Option<usize>,
    rows: Vec<Row>,
    templates: Vec<bindings::Template>,
    categories: Vec<String>,
    dirty: bool,
    #[serde(rename = "macro", skip_serializing_if = "Option::is_none")]
    picked: Option<Item>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileInfo {
    id: usize,
    name: String,
    installed: bool,
    dirty: bool,
    issue: Option<String>,
    can_delete: bool,
}

impl Session {
    fn open(library: &ComponentLibrary, workspace: &Workspace) -> Result<Self, String> {
        let folder = library
            .user_catalogue
            .as_deref()
            .ok_or("The private component catalogue is unavailable.")?;
        let original = files::Files::open(library.root.as_deref(), folder)?;
        let tabs: Vec<_> = original
            .entries()
            .iter()
            .enumerate()
            .map(|(id, file)| Tab {
                id,
                name: file.name.clone(),
                installed: file.installed,
                document: Document::open(&file.bytes),
                dirty: false,
            })
            .collect();
        Ok(Self {
            token: format!("bar-{}", NEXT.fetch_add(1, Ordering::Relaxed)),
            revision: 0,
            owner: workspace.active().interactive_owner(),
            inventory: library.identity.revision.clone(),
            active: tabs
                .iter()
                .position(|tab| !tab.installed)
                .or_else(|| (!tabs.is_empty()).then_some(0)),
            next_id: tabs.len(),
            original,
            tabs,
        })
    }

    fn view(&self, library: &ComponentLibrary, picked: Option<Item>) -> Reply {
        let files = self
            .tabs
            .iter()
            .enumerate()
            .map(|(i, tab)| FileInfo {
                id: tab.id,
                name: tab.name.clone(),
                installed: tab.installed,
                dirty: tab.dirty,
                issue: tab.document.as_ref().err().cloned(),
                can_delete: i > 0 && !tab.installed,
            })
            .collect();
        let current = self.active.and_then(|i| self.tabs.get(i));
        let rows = current
            .and_then(|tab| tab.document.as_ref().ok())
            .map_or_else(Vec::new, Document::rows);
        let dirty = self.tabs.len() != self.original.entries().len()
            || self.tabs.iter().any(|tab| tab.dirty);
        Reply::Dialog {
            view: Box::new(View {
                session: self.token.clone(),
                revision: self.revision,
                files,
                active: current.map(|t| t.id),
                rows,
                dirty,
                picked,
                templates: bindings::templates(library),
                categories: bindings::categories(library),
            }),
        }
    }

    fn check(&self, request: &Request) -> Result<(), String> {
        if request.session.as_deref() != Some(&self.token)
            || request.revision != Some(self.revision)
        {
            return Err("The component bar session changed. Retry from the current dialog.".into());
        }
        Ok(())
    }

    fn writable(&self) -> Result<usize, String> {
        let i = self
            .active
            .ok_or("Select or create a private registry first.")?;
        if self.tabs[i].installed {
            return Err("Installed component bars are read-only. Create a private file.".into());
        }
        Ok(i)
    }

    fn create(&mut self, raw: &str) -> Result<(), String> {
        let name = files::validate_name(raw)?;
        if self
            .tabs
            .iter()
            .any(|tab| tab.name.eq_ignore_ascii_case(&name))
            || self
                .original
                .entries()
                .iter()
                .any(|entry| entry.name.eq_ignore_ascii_case(&name))
        {
            return Err(format!(
                "{name} already exists. Choose another registry name."
            ));
        }
        if self.tabs.len() >= 2048 {
            return Err("Too many component bar files.".into());
        }
        let document = Document::open(&[])?;
        self.active = Some(self.tabs.len());
        self.tabs.push(Tab {
            id: self.next_id,
            name,
            installed: false,
            document: Ok(document),
            dirty: true,
        });
        self.next_id += 1;
        Ok(())
    }

    fn delete_file(&mut self) -> Result<(), String> {
        let i = self.writable()?;
        if i == 0 {
            return Err("The first component bar file cannot be deleted.".into());
        }
        let name = &self.tabs[i].name;
        for tab in self.tabs.iter().filter(|tab| !tab.installed) {
            if let Ok(doc)=&tab.document && doc.rows().iter().any(|row|
                matches!(&row.item,Item::Include{name:include} if include.eq_ignore_ascii_case(name))) {
                return Err(format!("{name} is included by {}.",tab.name));
            }
        }
        self.tabs.remove(i);
        self.active = Some(i - 1);
        Ok(())
    }

    fn update(
        &mut self,
        action: Action,
        library: &ComponentLibrary,
        path: Option<&Path>,
    ) -> Result<Option<Item>, String> {
        match action {
            Action::Select { id } => {
                let i = self
                    .tabs
                    .iter()
                    .position(|tab| tab.id == id)
                    .ok_or("Unknown registry file.")?;
                self.active = Some(i);
            }
            Action::Create { name } => self.create(&name)?,
            Action::DeleteFile => self.delete_file()?,
            Action::Reset => {
                let i = self.writable()?;
                let tab = &mut self.tabs[i];
                let original = self.original.entries().get(tab.id);
                tab.document =
                    Document::open(original.map_or(&[][..], |file| file.bytes.as_slice()));
                tab.dirty = original.is_none();
            }
            Action::Defaults => {
                let i = self.writable()?;
                let document = Document::open(&self.original.backup()?)?;
                self.set_document(i, document)?;
            }
            Action::Edit { change } => {
                let i = self.writable()?;
                let old = self.tabs[i].document.as_ref().map_err(Clone::clone)?;
                let mut next = old.clone();
                next.apply(change)?;
                bindings::validate_changes(library, &old.rows(), &next.rows())?;
                self.set_document(i, next)?;
            }
            Action::Browse => {
                self.writable()?;
                return path
                    .map(|file| bindings::picked_macro(library, file))
                    .transpose();
            }
            _ => return Err("Invalid component bar edit.".into()),
        }
        Ok(None)
    }

    fn set_document(&mut self, i: usize, document: Document) -> Result<(), String> {
        let bytes = document.encode()?;
        let tab = &mut self.tabs[i];
        tab.dirty = self
            .original
            .entries()
            .get(tab.id)
            .is_none_or(|file| file.bytes != bytes);
        tab.document = Ok(document);
        Ok(())
    }
}

impl Store {
    #[cfg(feature = "desktop")]
    pub(crate) const fn is_open(&self) -> bool {
        self.0.is_some()
    }

    fn current(&self, request: &Request) -> Result<&Session, String> {
        let session = self
            .0
            .as_ref()
            .ok_or("Open the Component Bar Editor first.")?;
        session.check(request)?;
        Ok(session)
    }

    pub(crate) fn wants_macro(&self, request: &Request) -> Result<bool, String> {
        if !matches!(request.action, Action::Browse) {
            return Ok(false);
        }
        self.current(request)?.writable()?;
        Ok(true)
    }

    pub(crate) fn dispatch(
        &mut self,
        request: Request,
        library: &mut ComponentLibrary,
        workspace: &mut Workspace,
        path: Option<&Path>,
    ) -> Result<Reply, String> {
        if matches!(request.action, Action::Open) {
            if self.0.is_some() {
                return Err("The Component Bar Editor is already open.".into());
            }
            let session = Session::open(library, workspace)?;
            let view = session.view(library, None);
            self.0 = Some(session);
            return Ok(view);
        }
        let current = self.current(&request)?;
        if matches!(request.action, Action::Close) {
            self.0 = None;
            return Ok(Reply::Closed);
        }
        if current.inventory != library.identity.revision
            || current.owner != workspace.active().interactive_owner()
        {
            return Err(
                "The document or component library changed. Cancel and reopen the editor.".into(),
            );
        }
        if matches!(request.action, Action::Save) {
            let reload = current.publish(library, workspace)?;
            self.0 = None;
            return Ok(Reply::Saved {
                reload: Box::new(reload),
            });
        }
        let session = self.0.as_mut().ok_or("Missing component bar session.")?;
        let picked = session.update(request.action, library, path)?;
        session.revision = session.revision.wrapping_add(1);
        Ok(session.view(library, picked))
    }
}
