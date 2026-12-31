//! The chart editor holds an optimistic snapshot, never a borrowed sheet or
//! a path to save. A successful apply is a single normal circuit undo step.
use super::{Editor, Snapshot, context::DocumentContext, selected_unlocked_component};
use tiara_circuit::schematic_file::{MACRO_RECORD_TAG, NativeMcu};

const STALE: &str = "The circuit or selected MCU changed. Return to the original selection or save a separate TFC copy.";

pub struct Source {
    context: DocumentContext,
    pub record: NativeMcu,
    pub component: String,
    id: u32,
}

impl Editor {
    pub(super) fn selected_mcu(&self, selection: &[u32]) -> Option<u32> {
        let [id] = selection else { return None };
        if !self.native_file || self.sheet.inside_macro() {
            return None;
        }
        let doc = self.sheet.document();
        let part = selected_unlocked_component(doc, *id).ok()?;
        if part.hidden || doc.native_component_class(part.id) != Some(MACRO_RECORD_TAG) {
            return None;
        }
        doc.native_mcu(part.id).ok().map(|_| *id)
    }

    pub(crate) fn mcu_source(&self, owner: &str, id: u32) -> Result<Source, String> {
        if owner != self.interactive_owner() || !self.native_file || self.sheet.inside_macro() {
            return Err(STALE.into());
        }
        let document = self.sheet.document();
        let part = selected_unlocked_component(document, id)?;
        if part.hidden {
            return Err("Select a visible MCU.".into());
        }
        Ok(Source {
            record: document.native_mcu(part.id)?,
            component: part.label.clone(),
            context: DocumentContext::capture(self),
            id,
        })
    }

    pub(crate) fn apply_mcu(
        &mut self,
        source: &mut Source,
        bytes: &[u8],
    ) -> Result<Snapshot, String> {
        if !self.native_file || !source.context.is_current(self) {
            return Err(STALE.into());
        }
        let doc = self.sheet.document();
        let part = selected_unlocked_component(doc, source.id).map_err(|_| STALE)?;
        if part.hidden || doc.native_mcu(part.id)? != source.record {
            return Err(STALE.into());
        }
        if source.record.payload() == bytes {
            return Ok(self.snapshot());
        }
        let mut candidate = self.sheet.clone();
        candidate.replace_native_mcu(part.id, &source.record, bytes)?;
        let record = candidate.document().native_mcu(part.id)?;
        if record.payload() != bytes || record.processor() != source.record.processor() {
            return Err("The updated MCU payload failed verification.".into());
        }
        let snapshot = self.accept_sheet(candidate, false)?;
        self.clear_analysis_repeat();
        source.context = DocumentContext::capture(self);
        source.record = record;
        Ok(snapshot)
    }
}
