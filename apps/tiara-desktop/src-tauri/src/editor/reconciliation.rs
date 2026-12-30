//! Compare block instances in two schematics. Only acceptance may edit the live sheet.
//! The picker captures a snapshot, so changing a file during review cannot
//! substitute unreviewed content or redirect reads to linked macro libraries.

use super::{Snapshot, Workspace, context::DocumentContext, has_extension, macro_wizard};
use serde::Serialize;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use tiara_circuit::schematic_document::{Document, reconciliation as blocks};
use tiara_circuit::{schematic_file, symbol_library::SymbolLibrary};
use tiara_core::macro_file;
use tiara_format_ports::Export;

const STALE: &str = "The schematic or comparison changed. Reopen Reconcile.";
static NEXT: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub struct Selected {
    file: String,
    document: Document,
}

impl Selected {
    #[cfg(test)]
    pub(crate) fn read(path: &Path) -> Result<Self, String> {
        Self::read_with(path, None)
    }

    pub(crate) fn read_with(path: &Path, library: Option<SymbolLibrary>) -> Result<Self, String> {
        let native = library.is_some();
        if native && !has_extension(path, schematic_file::EXTENSION) {
            return Err("Choose a native circuit (.tsc) to compare shared blocks.".into());
        }
        if !native && !has_extension(path, macro_file::EXTENSION) {
            return Err("Choose a TIARA draft (.tsm) to compare blocks.".into());
        }
        let bytes = macro_wizard::read_bytes(path, 64 * 1024 * 1024)?;
        let document = if let Some(mut library) = library {
            schematic_file::read_bytes_with_symbols(&bytes, &mut library).map_err(|why| {
                format!(
                    "Cannot compare {} as a native circuit. {why}",
                    path.display()
                )
            })?
        } else {
            macro_file::decode(&bytes)
                .map_err(|why| {
                    format!("Cannot compare {} as a TIARA draft. {why}", path.display())
                })?
                .circuit
        };
        Ok(Self {
            file: path.display().to_string(),
            document,
        })
    }
}

#[derive(Debug)]
pub(super) struct Session {
    token: String,
    context: DocumentContext,
    working: Document,
    selected: Option<Selected>,
}

#[derive(Debug, Serialize)]
pub struct Review {
    token: String,
    current: Vec<blocks::Row>,
    selected: Vec<blocks::Row>,
    file: Option<String>,
    changed: Vec<u32>,
}

impl Session {
    // The block IDs are local to the selected document. A token must never
    // authorize a later selection, even when the new file reuses those IDs.
    fn review(&mut self) -> Review {
        self.token = format!("reconcile-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let current = blocks::current(&self.working);
        let selected = self.selected.as_ref().map_or_else(Vec::new, |source| {
            blocks::compare(&self.working, &source.document)
        });
        let changed = self
            .working
            .parts()
            .iter()
            .filter_map(|part| {
                let body = self.working.macro_body(part.id)?;
                let original = self.context.document().macro_body(part.id)?;
                (!original.same_block(body)).then_some(part.id.number())
            })
            .collect();
        Review {
            token: self.token.clone(),
            current,
            selected,
            file: self.selected.as_ref().map(|source| source.file.clone()),
            changed,
        }
    }
}

impl Workspace {
    pub(crate) fn begin_reconciliation(&mut self, owner: &str) -> Result<Review, String> {
        let editor = self.active();
        if owner != editor.interactive_owner() {
            return Err(STALE.into());
        }
        let mut session = Box::new(Session {
            context: DocumentContext::capture(editor),
            token: String::new(),
            working: editor.sheet.document().clone(),
            selected: None,
        });
        let review = session.review();
        self.reconciliation = Some(session);
        Ok(review)
    }

    pub(crate) fn check_reconciliation(&self, token: &str) -> Result<(), String> {
        if self.reconciliation.as_ref().is_some_and(|session| {
            session.token == token && session.context.is_current(self.active())
        }) {
            Ok(())
        } else {
            Err(STALE.into())
        }
    }

    pub(crate) fn reconciliation_library(
        &self,
        token: &str,
    ) -> Result<Option<SymbolLibrary>, String> {
        self.check_reconciliation(token)?;
        let editor = self.active();
        Ok(editor.native_file.then(|| editor.symbols.clone()))
    }

    pub(crate) fn pick_reconciliation(
        &mut self,
        token: &str,
        source: Selected,
    ) -> Result<Review, String> {
        self.check_reconciliation(token)?;
        let session = self.reconciliation.as_mut().ok_or(STALE)?;
        session.selected = Some(source);
        Ok(session.review())
    }

    pub(crate) fn stage_reconciliation(
        &mut self,
        token: &str,
        ids: &[u32],
    ) -> Result<Review, String> {
        self.check_reconciliation(token)?;
        let session = self.reconciliation.as_mut().ok_or(STALE)?;
        let source = session
            .selected
            .as_ref()
            .ok_or("Choose a schematic to compare first.")?;
        blocks::copy(&mut session.working, &source.document, ids)?;
        Ok(session.review())
    }

    pub(crate) fn commit_reconciliation(&mut self, token: &str) -> Result<Snapshot, String> {
        self.check_reconciliation(token)?;
        let session = self.reconciliation.as_ref().ok_or(STALE)?;
        let mut candidate = self.active().sheet.clone();
        let snapshot = if blocks::commit(&mut candidate, &session.working)? {
            // accept_sheet already encodes and reopens native projects.
            if !self.active().native_file {
                // Moving a nested body into a deeper scope can exceed the draft
                // reader's nesting limit even though each source opened on its own.
                let mut bytes = Vec::new();
                let merged = macro_file::Macro {
                    circuit: candidate.project_document(),
                    ..self.active().macro_metadata.clone()
                };
                macro_file::Tsm
                    .export(&merged, &mut bytes)
                    .map_err(|why| why.to_string())?;
                macro_file::decode(&bytes)
                    .map_err(|why| format!("Cannot reopen the reconciled hierarchy. {why}"))?;
            }
            let editor = self.active_mut();
            let snapshot = editor.accept_sheet(candidate, false)?;
            editor.clear_analysis_repeat();
            snapshot
        } else {
            self.active().snapshot()
        };
        self.reconciliation = None;
        Ok(self.decorate(snapshot))
    }

    pub(crate) fn discard_reconciliation(&mut self, token: &str) {
        if self
            .reconciliation
            .as_ref()
            .is_some_and(|s| s.token == token)
        {
            self.reconciliation = None;
        }
    }
}

#[cfg(test)]
pub mod tests;
