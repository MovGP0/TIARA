use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_core::component_finder::{
    self as finder, IncrementalSearch, IncrementalSearchOutcome, MatchPosition, SearchResult,
};

use super::{Editor, ModelPreview, context::DocumentContext, has_extension};
use crate::ComponentLibrary;
use crate::library::{FinderInventory, FinderTarget};

const PAGE_SIZE: usize = 100;
static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Default)]
pub(super) struct FinderState {
    query: String,
    position: Option<MatchPosition>,
    history: Vec<String>,
    session: Option<Session>,
}

impl FinderState {
    pub(super) fn invalidate_inventory(&mut self) {
        self.session = None;
    }
}

#[derive(Debug)]
struct Session {
    id: String,
    revision: String,
    source: DocumentContext,
    inventory: FinderInventory,
    results: Vec<SearchResult>,
    selected: Option<usize>,
    offset: usize,
    searched: bool,
    typeahead: IncrementalSearch,
    preview: Option<ModelPreview>,
    reason: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinderInfo {
    pub session: String,
    pub revision: String,
    pub query: String,
    pub position: Option<MatchPosition>,
    pub history: Vec<String>,
    pub entries: Vec<SearchResult>,
    pub total: usize,
    pub offset: usize,
    pub limit: usize,
    pub selected: Option<u32>,
    pub selected_index: Option<usize>,
    pub searched: bool,
    pub can_insert: bool,
    pub help_available: bool,
    pub basic_kind: Option<&'static str>,
    pub preview: Option<ModelPreview>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum FinderSelection {
    Select { id: u32 },
    Step { delta: i32 },
    First,
    Last,
    Page { offset: usize },
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FinderChoice {
    pub document_id: String,
    pub tool: String,
    pub name: String,
}

#[derive(Debug)]
pub struct PreparedFinderExport {
    source: DocumentContext,
    session: String,
    bytes: Vec<u8>,
}

fn token() -> String {
    format!("finder-{}", NEXT_SESSION.fetch_add(1, Ordering::Relaxed))
}

impl Editor {
    /// # Errors
    /// Reports a runtime inventory that exceeds the result identifier width.
    pub fn open_finder(&mut self, library: &ComponentLibrary) -> Result<FinderInfo, String> {
        self.finder.session = Some(Session {
            id: token(),
            revision: token(),
            source: DocumentContext::capture(self),
            inventory: library.finder_inventory()?,
            results: Vec::new(),
            selected: None,
            offset: 0,
            searched: false,
            typeahead: IncrementalSearch::default(),
            preview: None,
            reason: None,
        });
        self.finder_info()
    }

    fn finder_session(&self, id: &str) -> Result<&Session, String> {
        let session = self
            .finder
            .session
            .as_ref()
            .filter(|session| session.id == id)
            .ok_or("This Find Component session is no longer active.")?;
        if !session.source.is_current(self) {
            return Err("The circuit or scope changed. Close and reopen Find Component.".into());
        }
        Ok(session)
    }

    fn finder_session_mut(&mut self, id: &str) -> Result<&mut Session, String> {
        self.finder_session(id)?;
        self.finder
            .session
            .as_mut()
            .ok_or_else(|| "This Find Component session is no longer active.".into())
    }

    fn finder_revision(&self, id: &str, revision: &str) -> Result<&Session, String> {
        let session = self.finder_session(id)?;
        if session.revision != revision {
            return Err("The component search changed. Use the current results.".into());
        }
        Ok(session)
    }

    /// # Errors
    /// Refuses stale owners and oversized input; changing input invalidates results.
    pub fn change_finder_input(
        &mut self,
        session: &str,
        query: String,
        position: Option<MatchPosition>,
    ) -> Result<FinderInfo, String> {
        self.finder_session(session)?;
        if query.len() > 4096 {
            return Err("Use a component search of at most 4096 bytes.".into());
        }
        self.finder.query = query;
        self.finder.position = position;
        let pending = self.finder_session_mut(session)?;
        pending.revision = token();
        pending.results.clear();
        pending.selected = None;
        pending.offset = 0;
        pending.searched = false;
        pending.typeahead = IncrementalSearch::default();
        pending.preview = None;
        pending.reason = None;
        self.finder_info()
    }

    /// # Errors
    /// Refuses replaced documents, scopes, or sessions without changing a circuit.
    pub fn search_finder(
        &mut self,
        id: &str,
        library: &ComponentLibrary,
    ) -> Result<FinderInfo, String> {
        let results = finder::search(
            &self.finder_session(id)?.inventory.entries,
            &self.finder.query,
            self.finder.position,
        );
        if !results.is_empty()
            && !self
                .finder
                .history
                .iter()
                .any(|query| query.eq_ignore_ascii_case(&self.finder.query))
        {
            self.finder.history.insert(0, self.finder.query.clone());
        }
        let session = self.finder_session_mut(id)?;
        session.revision = token();
        session.selected = (!results.is_empty()).then_some(0);
        session.offset = 0;
        session.results = results;
        session.searched = true;
        session.typeahead = IncrementalSearch::default();
        self.refresh_finder_preview(id, library)?;
        self.finder_info()
    }

    /// # Errors
    /// A result must belong to the current query revision. Invalid moves are refused.
    pub fn select_finder(
        &mut self,
        id: &str,
        revision: &str,
        action: FinderSelection,
        library: &ComponentLibrary,
    ) -> Result<FinderInfo, String> {
        self.finder_revision(id, revision)?;
        let session = self.finder_session_mut(id)?;
        let total = session.results.len();
        if total == 0 {
            return self.finder_info();
        }
        let at = match action {
            FinderSelection::Select { id } => session
                .results
                .iter()
                .position(|row| row.component_id == id)
                .ok_or("This component is not in the current search results.")?,
            FinderSelection::Step { delta } => {
                if ![-8, -1, 1, 8].contains(&delta) {
                    return Err("Use a supported component-list move.".into());
                }
                session
                    .selected
                    .unwrap_or(0)
                    .saturating_add_signed(delta as isize)
                    .min(total - 1)
            }
            FinderSelection::First => 0,
            FinderSelection::Last => total - 1,
            FinderSelection::Page { offset } => {
                (offset / PAGE_SIZE * PAGE_SIZE).min((total - 1) / PAGE_SIZE * PAGE_SIZE)
            }
        };
        session.selected = Some(at);
        session.offset = at / PAGE_SIZE * PAGE_SIZE;
        self.refresh_finder_preview(id, library)?;
        self.finder_info()
    }

    /// # Errors
    /// Refuses stale sessions and query revisions before applying type-ahead.
    pub fn finder_key(
        &mut self,
        id: &str,
        revision: &str,
        key: char,
        now_ms: i32,
        library: &ComponentLibrary,
    ) -> Result<FinderInfo, String> {
        self.finder_revision(id, revision)?;
        let session = self.finder_session_mut(id)?;
        if let IncrementalSearchOutcome::Search(prefix) = session.typeahead.apply_key(key, now_ms) {
            let prefix = prefix.to_ascii_uppercase();
            if let Some(at) = session
                .results
                .iter()
                .position(|row| row.name.to_ascii_uppercase().starts_with(&prefix))
            {
                session.selected = Some(at);
                session.offset = at / PAGE_SIZE * PAGE_SIZE;
            }
        }
        self.refresh_finder_preview(id, library)?;
        self.finder_info()
    }

    fn refresh_finder_preview(
        &mut self,
        id: &str,
        library: &ComponentLibrary,
    ) -> Result<(), String> {
        let session = self.finder_session(id)?;
        let target = session
            .selected
            .and_then(|at| session.results.get(at))
            .map(|row| session.inventory.target(row.component_id))
            .transpose()?
            .cloned();
        let preview = match target {
            Some(FinderTarget::Basic(kind))
                if self.native_file
                    && !tiara_circuit::draft_symbols::definition(kind)
                        .is_some_and(|symbol| symbol.native_stock) =>
            {
                Err(format!("Native TSC placement is not supported for {kind}."))
            }
            Some(FinderTarget::Basic(_)) | None => Ok(None),
            Some(FinderTarget::Model(_)) if self.native_file => {
                Err("Registry and catalogue placement into native TSC is not supported yet.".into())
            }
            Some(FinderTarget::Model(id)) => library
                .model(id)
                .and_then(|entry| self.preview_model(entry))
                .map(Some),
            Some(FinderTarget::Component(id)) => library
                .component(&id)
                .and_then(|entry| {
                    if self.native_file && crate::library::native_registry_kind(&entry).is_none() {
                        return Err("Registry and catalogue placement into native TSC is not supported yet.".into());
                    }
                    self.preview_component(&entry)
                })
                .map(Some),
        };
        let session = self.finder_session_mut(id)?;
        match preview {
            Ok(preview) => {
                session.preview = preview;
                session.reason = None;
            }
            Err(reason) => {
                session.preview = None;
                session.reason = Some(reason);
            }
        }
        Ok(())
    }

    fn finder_info(&self) -> Result<FinderInfo, String> {
        let session = self
            .finder
            .session
            .as_ref()
            .ok_or("This Find Component session is no longer active.")?;
        let selected = session
            .selected
            .and_then(|at| session.results.get(at))
            .map(|row| row.component_id);
        let basic_kind = selected
            .and_then(|id| session.inventory.target(id).ok())
            .and_then(|target| match target {
                FinderTarget::Basic(kind) => Some(*kind),
                _ => None,
            });
        Ok(FinderInfo {
            session: session.id.clone(),
            revision: session.revision.clone(),
            query: self.finder.query.clone(),
            position: self.finder.position,
            history: self.finder.history.clone(),
            entries: session
                .results
                .iter()
                .skip(session.offset)
                .take(PAGE_SIZE)
                .cloned()
                .collect(),
            total: session.results.len(),
            offset: session.offset,
            limit: PAGE_SIZE,
            selected,
            selected_index: session.selected,
            searched: session.searched,
            can_insert: selected.is_some() && session.reason.is_none(),
            help_available: crate::help::file().is_some(),
            basic_kind,
            preview: session.preview.clone(),
            reason: session.reason.clone(),
        })
    }

    /// # Errors
    /// Refuses stale, missing, unsupported, or unpreviewed selections.
    pub fn insert_finder(
        &mut self,
        id: &str,
        revision: &str,
        library: &ComponentLibrary,
    ) -> Result<FinderChoice, String> {
        self.finder_revision(id, revision)?;
        self.refresh_finder_preview(id, library)?;
        let session = self.finder_session(id)?;
        if let Some(reason) = &session.reason {
            return Err(reason.clone());
        }
        let row = session
            .selected
            .and_then(|at| session.results.get(at))
            .ok_or("Select a component before Insert.")?;
        let target = session.inventory.target(row.component_id)?;
        let tool = match target {
            FinderTarget::Basic(kind) => (*kind).to_owned(),
            FinderTarget::Model(id) => format!("model:{id}"),
            FinderTarget::Component(id) => format!("component:{id}"),
        };
        Ok(FinderChoice {
            document_id: self.snapshot().document_id,
            tool,
            name: row.name.clone(),
        })
    }

    /// # Errors
    /// Refuses a changed document/scope or closed finder before the native picker.
    pub fn prepare_finder_export(&self, id: &str) -> Result<PreparedFinderExport, String> {
        let session = self.finder_session(id)?;
        Ok(PreparedFinderExport {
            source: DocumentContext::capture(self),
            session: id.to_owned(),
            bytes: finder::build_catalogue_inventory(&session.inventory).into_bytes(),
        })
    }

    /// # Errors
    /// Cancellation writes nothing. Changed owners, wrong extensions, and file
    /// errors are refused without changing the document or its saved checkpoint.
    pub fn export_finder(
        &self,
        prepared: &PreparedFinderExport,
        path: Option<&Path>,
    ) -> Result<Option<PathBuf>, String> {
        let Some(path) = path else {
            return Ok(None);
        };
        self.finder_session(&prepared.session)?;
        if !prepared.source.is_current(self) {
            return Err("The circuit or scope changed while Save List was active.".into());
        }
        if !has_extension(path, "txt") {
            return Err("Save the component inventory as a text file (.txt).".into());
        }
        self.protect_output_path(path)?;
        std::fs::write(path, &prepared.bytes)
            .map_err(|error| format!("{}: {error}", path.display()))?;
        Ok(Some(path.to_path_buf()))
    }

    pub fn close_finder(&mut self, id: &str) {
        if self
            .finder
            .session
            .as_ref()
            .is_some_and(|session| session.id == id)
        {
            self.finder.session = None;
        }
    }
}

#[cfg(test)]
#[path = "finder_tests.rs"]
mod tests;
