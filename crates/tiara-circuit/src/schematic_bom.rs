//! The four reusable Bill of Materials values on a native schematic component.
use std::sync::{Arc, LazyLock};

use super::{Document, Id, Part, Sheet};
use crate::schematic_file::{module_name::Module, parameters};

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
    /// Footprint prefix shown by native Properties, without the package owner.
    #[must_use]
    pub fn native_module_name(&self) -> Option<&str> {
        self.native_module
            .as_ref()
            .map(|module| module.name.as_str())
    }

    /// A saved pin mapping is specific to its original module.
    #[must_use]
    pub fn module_name_editable(&self) -> bool {
        !self.locked
            && self
                .native_module
                .as_ref()
                .is_some_and(|module| !module.swapped)
    }

    // Structured assignments are already compared and persisted as packages.
    pub(super) fn unmapped_module_name(&self) -> Option<&str> {
        self.native_module_name()
            .filter(|name| !name.is_empty() && self.native_package_selection().is_none())
    }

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
    /// Multi-unit assignments need a catalogue check in the Footprint Name
    /// Editor even if the other units are absent from this sheet.
    #[must_use]
    pub fn has_package_units(&self, part: &Part) -> bool {
        part.native_package().is_some_and(|package| {
            package.unit != 1
                || (!part.label.is_empty()
                    && self.parts.iter().any(|other| {
                        other.id != part.id
                            && other.label == part.label
                            && self.native_component_class(other.id)
                                == self.native_component_class(part.id)
                            && other
                                .native_package()
                                .is_some_and(|p| p.component == package.component)
                    }))
        })
    }

    pub(super) fn has_unmapped_module_names(&self) -> bool {
        self.parts
            .iter()
            .any(|part| part.unmapped_module_name().is_some())
            || self
                .macro_bodies
                .values()
                .any(Self::has_unmapped_module_names)
    }

    pub(super) fn has_bom_values(&self) -> bool {
        self.parts
            .iter()
            .any(|part| part.populated_bom_parameters().is_some())
            || self.macro_bodies.values().any(Self::has_bom_values)
    }
}

impl Sheet {
    pub(crate) fn load_module(&mut self, id: Id, module: Module) {
        if let Some(part) = self.document.parts.iter_mut().rev().find(|p| p.id == id) {
            part.native_module = Some(Arc::new(module));
        }
    }

    /// Change the visible module prefix while keeping the native owner and unit.
    ///
    /// # Errors
    /// Rejects unverified fields, unsafe assignments and unrepresentable text.
    pub fn set_module_name(&mut self, id: Id, name: &str) -> Result<bool, String> {
        self.edit_material_properties(id, None, Some(name), true)
    }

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
        self.edit_material_properties(id, Some(values), None, true)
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
        self.apply_material_properties(before, id, Some(values), None)
    }

    /// Append the Module Name and BOM fields to the candidate Properties
    /// edit without taking another undo snapshot. Discard the candidate on error.
    ///
    /// # Errors
    /// Rejects stale snapshots, unsupported parts and invalid field values.
    pub fn apply_material_properties(
        &mut self,
        before: &Self,
        id: Id,
        bom: Option<[String; 4]>,
        module_name: Option<&str>,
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
            || current.native_module != original.native_module
        {
            return Err("The component changed. Reopen Properties.".into());
        }
        if self.document.same_contents(&before.document) {
            return self.edit_material_properties(id, bom, module_name, true);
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
        self.edit_material_properties(id, bom, module_name, false)
    }

    fn edit_material_properties(
        &mut self,
        id: Id,
        bom: Option<[String; 4]>,
        module_name: Option<&str>,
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
        let bom = bom.filter(|values| part.native_bom_parameters() != Some(values));
        if let Some(values) = &bom {
            if part.native_bom_parameters().is_none() {
                return Err(format!(
                    "{} has no editable native Bill of Materials parameters.",
                    part.label
                ));
            }
            parameters::validate(values)?;
        }
        let module = if let Some(name) =
            module_name.filter(|name| part.native_module_name() != Some(*name))
        {
            let current = part
                .native_module
                .as_ref()
                .ok_or_else(|| format!("{} has no editable native Module Name.", part.label))?;
            if self.document.has_package_units(part) {
                return Err(
                    "Use the footprint list to change all units of this component together.".into(),
                );
            }
            Some(current.edited(name)?)
        } else {
            None
        };
        if bom.is_none() && module.is_none() {
            return Ok(true);
        }
        if remember {
            self.remember();
        }
        let part = &mut self.document.parts[index];
        if let Some(values) = bom {
            part.native_bom = Some(shared(values));
        }
        if let Some((module, selection)) = module {
            part.native_module = Some(Arc::new(module));
            part.native_package = selection.map(Arc::new);
        }
        Ok(true)
    }
}
