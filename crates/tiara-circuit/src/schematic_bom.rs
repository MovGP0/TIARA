//! The four reusable Bill of Materials values on a native schematic component.
use std::sync::{Arc, LazyLock};

use super::{Document, Id, Part, Sheet};
use crate::schematic_file::parameters;

fn shared(values: [String; 4]) -> Arc<[String; 4]> {
    // Most native components have a verified but entirely empty table.
    static EMPTY: LazyLock<Arc<[String; 4]>> = LazyLock::new(Arc::default);
    if values.iter().all(String::is_empty) {
        Arc::clone(&EMPTY)
    } else {
        Arc::new(values)
    }
}

impl Part {
    /// User-defined BOM values in native key order. An empty field means
    /// unset. None means that the part has no verified parameter table.
    #[must_use]
    pub fn native_bom_parameters(&self) -> Option<&[String; 4]> {
        self.native_bom.as_deref()
    }

    pub(super) fn populated_bom_parameters(&self) -> Option<&[String; 4]> {
        self.native_bom_parameters()
            .filter(|values| values.iter().any(|value| !value.is_empty()))
    }
}

impl Document {
    pub(super) fn has_bom_values(&self) -> bool {
        self.parts
            .iter()
            .any(|part| part.populated_bom_parameters().is_some())
            || self.macro_bodies.values().any(Self::has_bom_values)
    }
}

impl Sheet {
    pub(crate) fn load_bom_parameters(&mut self, id: Id, values: [String; 4]) {
        if let Some(part) = self.document.parts.iter_mut().rev().find(|p| p.id == id) {
            part.native_bom = Some(shared(values));
        }
    }

    /// Edit all four native BOM fields in one undo step. Missing and locked
    /// parts return false. Submitting unchanged values keeps the redo branch.
    ///
    /// # Errors
    /// Rejects unverified records and values the native format cannot encode.
    pub fn set_bom_parameters(&mut self, id: Id, values: [String; 4]) -> Result<bool, String> {
        self.edit_bom_parameters(id, values, true)
    }

    /// Apply the BOM portion of a Properties dialog to a candidate sheet
    /// after a component-specific edit. Both edits share a single undo step.
    /// Discard the candidate on error.
    ///
    /// # Errors
    /// Rejects stale snapshots, unsupported parts and unrepresentable values.
    pub fn apply_bom_parameters(
        &mut self,
        before: &Self,
        id: Id,
        values: [String; 4],
    ) -> Result<bool, String> {
        let Some(original) = before
            .document
            .parts
            .iter()
            .find(|part| part.id == id && !part.locked)
        else {
            return Ok(false);
        };
        let Some(current) = self
            .document
            .parts
            .iter()
            .find(|part| part.id == id && !part.locked)
        else {
            return Ok(false);
        };
        if self.scope_path() != before.scope_path()
            || self.document.native_component_class(id)
                != before.document.native_component_class(id)
            || current.native_bom != original.native_bom
        {
            return Err("The component changed. Reopen Properties.".into());
        }
        if self.document.same_contents(&before.document) {
            return self.set_bom_parameters(id, values);
        }
        // A full history has the same length before and after a push. Verify
        // the actual checkpoint and keep it instead of recording a second one.
        if !self
            .behind
            .last()
            .is_some_and(|old| old.same_contents(&before.document))
        {
            return Err("The schematic changed. Reopen Properties.".into());
        }
        self.edit_bom_parameters(id, values, false)
    }

    fn edit_bom_parameters(
        &mut self,
        id: Id,
        values: [String; 4],
        remember: bool,
    ) -> Result<bool, String> {
        let Some(index) = self
            .document
            .parts
            .iter()
            .position(|part| part.id == id && !part.locked)
        else {
            return Ok(false);
        };
        let part = &self.document.parts[index];
        let current = part.native_bom_parameters().ok_or_else(|| {
            format!(
                "{} has no editable native Bill of Materials parameters.",
                part.label
            )
        })?;
        if *current == values {
            return Ok(true);
        }
        parameters::validate(&values)?;
        if remember {
            self.remember();
        }
        self.document.parts[index].native_bom = Some(shared(values));
        Ok(true)
    }
}
