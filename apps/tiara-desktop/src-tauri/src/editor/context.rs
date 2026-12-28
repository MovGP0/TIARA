use tiara_circuit::schematic_document::{Document, ScopeStep};
use tiara_simulation::instrument::{ChannelId, CircuitId, InstrumentId};

use super::Editor;

pub(super) fn meter_channel(
    circuit: CircuitId,
    id: tiara_circuit::schematic_document::Id,
) -> ChannelId {
    ChannelId {
        instrument: InstrumentId {
            circuit,
            instance: u64::from(id.number()),
        },
        channel: 0,
    }
}

/// Semantic source identity for work performed without holding the editor lock.
#[derive(Debug)]
pub(super) struct DocumentContext {
    generation: u64,
    project: Document,
    scope: Document,
    path: Vec<ScopeStep>,
}

impl DocumentContext {
    pub(super) const fn document(&self) -> &Document {
        &self.scope
    }

    pub(super) const fn circuit(&self) -> CircuitId {
        CircuitId(self.generation)
    }

    pub(super) fn capture(editor: &Editor) -> Self {
        Self {
            generation: editor.document_generation,
            project: editor.sheet.project_document(),
            scope: editor.sheet.document().clone(),
            path: editor.sheet.scope_path(),
        }
    }

    pub(super) fn is_current(&self, editor: &Editor) -> bool {
        editor.document_generation == self.generation
            && editor.sheet.document().faults_enabled() == self.scope.faults_enabled()
            && editor.sheet.scope_path() == self.path
            && editor.sheet.document().same_contents(&self.scope)
            && editor.sheet.project_document().same_contents(&self.project)
    }
}
