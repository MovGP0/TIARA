#![expect(
    clippy::empty_enums,
    reason = "Serde generates empty field enums for fieldless command objects"
)]

//! Component Explorer rows and navigation, owned by the real workspace.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_circuit::schematic_document::{Id, Point};

use super::{DocumentContext, Snapshot, Workspace};
use crate::ComponentProperties;

mod search;

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplorerRow {
    pub node: String,
    pub identity: String,
    pub parent: Option<String>,
    pub label: String,
    pub owner: String,
    pub part: Option<u32>,
    pub properties_available: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExplorerInfo {
    pub session: String,
    pub rows: Vec<ExplorerRow>,
    pub selected: Option<String>,
    pub query: String,
    pub search_available: bool,
}

#[derive(Debug, Serialize)]
pub struct ExplorerReply {
    pub info: Option<ExplorerInfo>,
    pub document: Option<Snapshot>,
    pub reveal: Option<Point>,
    pub properties: Option<ComponentProperties>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum ExplorerAction {
    Open {},
    Refresh {
        session: String,
    },
    Select {
        session: String,
        node: String,
    },
    Properties {
        session: String,
        node: String,
    },
    Search {
        session: String,
        query: String,
        next: bool,
    },
    Close {
        session: String,
    },
}

#[derive(Debug)]
struct Page {
    owner: String,
    name: String,
    context: DocumentContext,
}

#[derive(Debug, Clone, Copy)]
struct Target {
    page: usize,
    part: Option<Id>,
}

#[derive(Debug)]
pub(super) struct Session {
    info: ExplorerInfo,
    pages: Vec<Page>,
    targets: Vec<Target>,
    cursor: usize,
}

impl Workspace {
    /// Handles the explorer without giving the webview raw page/object access.
    /// # Errors
    /// Refuses closed views, stale circuit contexts and unavailable comparisons.
    pub fn component_explorer(&mut self, action: ExplorerAction) -> Result<ExplorerReply, String> {
        match action {
            ExplorerAction::Open {} => Ok(self.refresh_explorer(None)),
            ExplorerAction::Refresh { session } => {
                self.explorer_session(&session)?;
                if self.explorer_is_current() {
                    return Ok(self.explorer_reply(None, None));
                }
                let previous = self.explorer.take();
                Ok(self.refresh_explorer(previous))
            }
            ExplorerAction::Close { session } => {
                self.explorer_session(&session)?;
                self.explorer = None;
                Ok(ExplorerReply {
                    info: None,
                    document: None,
                    reveal: None,
                    properties: None,
                })
            }
            ExplorerAction::Select { session, node } => {
                self.explorer_select_request(&session, &node, false)
            }
            ExplorerAction::Properties { session, node } => {
                self.explorer_select_request(&session, &node, true)
            }
            ExplorerAction::Search {
                session,
                query,
                next,
            } => {
                let view = self.explorer_session(&session)?;
                if view.pages.len() != self.open.len() {
                    return Err("The open circuits changed. Refresh Component Explorer.".into());
                }
                for page in &view.pages {
                    self.explorer_page(page)?;
                }
                let labels = view
                    .info
                    .rows
                    .iter()
                    .map(|row| row.label.clone())
                    .collect::<Vec<_>>();
                let index = search::find(&labels, &query, if next { view.cursor } else { 0 })?;
                let view = self
                    .explorer
                    .as_mut()
                    .ok_or("Component Explorer is closed.")?;
                view.info.query = query;
                if let Some(index) = index {
                    let reply = self.select_explorer(index, false)?;
                    if let Some(view) = &mut self.explorer {
                        view.cursor = index + 1;
                    }
                    Ok(reply)
                } else {
                    Ok(self.explorer_reply(None, None))
                }
            }
        }
    }

    fn refresh_explorer(&mut self, previous: Option<Session>) -> ExplorerReply {
        let session = format!("explorer-{}", NEXT_SESSION.fetch_add(1, Ordering::Relaxed));
        let mut rows = Vec::new();
        let mut pages = Vec::new();
        let mut targets = Vec::new();
        for (page, document) in self.open.iter().enumerate() {
            let owner = document.id();
            let identity = format!("{owner}/{:?}", document.editor.sheet.scope_path());
            rows.push(ExplorerRow {
                node: format!("{session}/{}", rows.len()),
                identity: identity.clone(),
                parent: None,
                label: document.name(),
                owner: owner.clone(),
                part: None,
                properties_available: false,
            });
            targets.push(Target { page, part: None });
            pages.push(Page {
                owner: owner.clone(),
                name: document.name(),
                context: DocumentContext::capture(&document.editor),
            });
            for part in document.editor.sheet.document().parts() {
                rows.push(ExplorerRow {
                    node: format!("{session}/{}", rows.len()),
                    identity: format!("{identity}/{}", part.id.number()),
                    parent: Some(identity.clone()),
                    label: format!("{} ({})", part.label, part.kind),
                    owner: owner.clone(),
                    part: Some(part.id.number()),
                    properties_available: !part.locked,
                });
                targets.push(Target {
                    page,
                    part: Some(part.id),
                });
            }
        }
        let (selected, query, cursor) = previous.map_or_else(
            || (None, "<Search>".into(), 0),
            |view| (view.info.selected, view.info.query, view.cursor),
        );
        let selected = selected.filter(|identity| rows.iter().any(|row| row.identity == *identity));
        self.explorer = Some(Session {
            info: ExplorerInfo {
                session,
                rows,
                selected,
                query,
                search_available: cfg!(windows),
            },
            cursor,
            pages,
            targets,
        });
        self.explorer_reply(None, None)
    }

    fn explorer_session(&self, session: &str) -> Result<&Session, String> {
        self.explorer
            .as_ref()
            .filter(|view| view.info.session == session)
            .ok_or_else(|| "This Component Explorer view is no longer open.".into())
    }

    fn explorer_is_current(&self) -> bool {
        self.explorer.as_ref().is_some_and(|view| {
            view.pages.len() == self.open.len()
                && view.pages.iter().zip(&self.open).all(|(page, document)| {
                    page.owner == document.id()
                        && page.name == document.name()
                        && page.context.is_current(&document.editor)
                })
        })
    }

    fn explorer_page(&self, page: &Page) -> Result<usize, String> {
        self.open
            .iter()
            .position(|document| {
                document.id() == page.owner && page.context.is_current(&document.editor)
            })
            .ok_or_else(|| {
                "The circuit changed. Refresh Component Explorer before selecting it.".into()
            })
    }

    fn explorer_select_request(
        &mut self,
        session: &str,
        node: &str,
        edit: bool,
    ) -> Result<ExplorerReply, String> {
        let index = self
            .explorer_session(session)?
            .info
            .rows
            .iter()
            .position(|row| row.node == node)
            .ok_or("This Component Explorer row no longer exists.")?;
        self.select_explorer(index, edit)
    }

    fn select_explorer(&mut self, index: usize, edit: bool) -> Result<ExplorerReply, String> {
        let view = self
            .explorer
            .as_ref()
            .ok_or("Component Explorer is closed.")?;
        let target = view
            .targets
            .get(index)
            .ok_or("This Component Explorer row no longer exists.")?;
        let page = self.explorer_page(&view.pages[target.page])?;
        let identity = view.info.rows[index].identity.clone();
        let part = target.part;
        if edit && !view.info.rows[index].properties_available {
            return Err("Select one unlocked component to edit its properties.".into());
        }
        let mut properties = None;
        let reveal = if let Some(id) = part {
            let at = self.open[page]
                .editor
                .sheet
                .document()
                .parts()
                .iter()
                .find(|part| part.id == id)
                .ok_or("This component no longer exists.")?
                .at;
            self.active = page;
            self.active_mut().sheet.clear_selection();
            self.active_mut().sheet.select(id, false);
            if edit {
                properties = Some(self.active_mut().component_properties(id.number())?);
            }
            Some(at)
        } else {
            // A root clears the current selection; main does not activate that root's page.
            self.active_mut().sheet.clear_selection();
            None
        };
        if let Some(view) = &mut self.explorer {
            view.info.selected = Some(identity);
        }
        let mut reply = self.explorer_reply(Some(self.snapshot()), reveal);
        reply.properties = properties;
        Ok(reply)
    }

    fn explorer_reply(&self, document: Option<Snapshot>, reveal: Option<Point>) -> ExplorerReply {
        ExplorerReply {
            info: self.explorer.as_ref().map(|view| view.info.clone()),
            document,
            reveal,
            properties: None,
        }
    }
}

#[cfg(test)]
#[path = "explorer/tests.rs"]
mod tests;
