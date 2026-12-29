//! A definition belongs to the placed body. Its defaults do not rename a
//! wired instance or overwrite the declaration used to verify a SPICE link.
use super::{Document, Id, Pin, Sheet};
use crate::macro_interface::Source;
use serde::{Deserialize, Serialize};

const SELECT: &str = "Select one visible, unlocked TIARA macro.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Defaults {
    label: String,
    parameters: String,
}

impl Defaults {
    pub(super) fn validate(&self, body: &Document) -> Result<(), &'static str> {
        let interface = body.macro_interface().ok_or(SELECT)?;
        if self.label.is_empty()
            || self.label.len() > 128
            || !self.label.bytes().all(|b| b.is_ascii_alphabetic())
        {
            return Err("Use up to 128 letters for the default reference prefix.");
        }
        if self.parameters.len() > 65536
            || self
                .parameters
                .chars()
                .any(|c| c.is_control() && !c.is_ascii_whitespace())
        {
            return Err("Use a parameter list of at most 64 KiB without control characters.");
        }
        if !self.parameters.is_empty()
            && !matches!(&interface.source, Source::Spice { defaults, .. } if !defaults.trim().is_empty())
        {
            return Err("This macro has no declared SPICE parameters.");
        }
        Ok(())
    }
}

impl Document {
    #[must_use]
    pub fn macro_label(&self) -> &str {
        self.macro_defaults.as_ref().map_or("U", |d| &d.label)
    }

    #[must_use]
    pub fn macro_parameters(&self) -> &str {
        self.macro_defaults.as_ref().map_or("", |d| &d.parameters)
    }

    /// Set defaults on a detached body. Parameter expressions are resolved
    /// against the containing sheet when applying the edit and netlisting.
    /// # Errors
    /// Refuses invalid prefixes or parameters on a non-parameterized body.
    pub fn with_macro_defaults(
        mut self,
        label: String,
        parameters: String,
    ) -> Result<Self, &'static str> {
        let label = if label.is_empty() {
            "U".to_owned()
        } else {
            label
        };
        let defaults = Defaults { label, parameters };
        defaults.validate(&self)?;
        self.macro_defaults =
            (defaults.label != "U" || !defaults.parameters.is_empty()).then(|| defaults.into());
        Ok(self)
    }
}

pub struct Edit {
    pub name: String,
    pub label: String,
    pub parameters: String,
    pub embed: bool,
    /// An absent replacement preserves even a customized block layout.
    pub shape: Option<Replacement>,
}

pub struct Replacement {
    pub library: Option<String>,
    pub device: Option<String>,
    pub pins: Vec<Pin>,
}

impl Sheet {
    /// Change one placed definition, pin geometry and wire ends in one undo step.
    /// # Errors
    /// Rejects an ineligible owner, unsafe pin changes and unavailable source data.
    pub fn edit_macro_properties(&mut self, id: Id, edit: Edit) -> Result<(), String> {
        self.edit_macro_properties_with_vhdl(id, edit, None)
    }

    /// Replace a compiled VHDL body and properties in one undo step.
    /// # Errors
    /// Rejects incompatible port edits and changes to locked or stale instances.
    pub fn edit_macro_properties_with_vhdl(
        &mut self,
        id: Id,
        edit: Edit,
        vhdl: Option<std::sync::Arc<str>>,
    ) -> Result<(), String> {
        if self.document.selection.len() != 1
            || !self.document.is_selected(id)
            || self.document.native_source().is_some()
        {
            return Err(SELECT.into());
        }
        let mut next = self.document.clone();
        let part = next
            .parts
            .iter_mut()
            .find(|p| p.id == id && p.kind == "Macro" && !p.hidden && !p.locked)
            .ok_or(SELECT)?;
        let body = next.macro_bodies.remove(&id).ok_or(SELECT)?;
        let mut interface = body.macro_interface().ok_or(SELECT)?.clone();
        if !interface.matches_pins(&part.pins) {
            return Err("The macro no longer matches its saved pins.".into());
        }
        if part.value == interface.name {
            part.value.clone_from(&edit.name);
        }
        interface.name = edit.name;
        if let Some(replacement) = vhdl {
            let Source::Vhdl { entity, source } = &interface.source else {
                return Err("Only a VHDL macro can accept replacement VHDL source.".into());
            };
            if interface.vhdl_ports(entity, source)?
                != interface.vhdl_ports(entity, &replacement)?
            {
                return Err("The VHDL port directions changed. Create a new macro.".into());
            }
            interface.source = Source::Vhdl {
                entity: entity.clone(),
                source: replacement,
            };
        }
        if edit.embed {
            let Source::Spice { link, embedded, .. } = &mut interface.source else {
                return Err("Only linked SPICE macros can be embedded.".into());
            };
            let snapshot = link
                .take()
                .and_then(|saved| saved.snapshot)
                .ok_or("Resolve the SPICE library before embedding this macro.")?;
            *embedded = Some(snapshot);
        }
        // The name is part of the generated symbol. A wider name can move
        // its right edge even when the user kept the original layout.
        if edit.shape.is_none()
            && interface.layout.is_some()
            && let crate::device_catalogue::Symbol::Block(block) = interface.symbol()
            && let pins = block.drawing()?.pins
            && pins != part.pins
        {
            part.pins = pins;
            let mapping = (0..part.pins.len()).map(Some).collect::<Vec<_>>();
            next.route_symbol_wires(&self.document, id, &mapping)?;
        } else if let Some(shape) = edit.shape {
            // Both pin numbers and names are addressable by virtual labels.
            if matches!(interface.source, Source::Block { .. })
                || !shape
                    .pins
                    .iter()
                    .map(|p| &p.name)
                    .eq(part.pins.iter().map(|p| &p.name))
            {
                return Err("A replacement shape must keep the same pin names and order.".into());
            }
            interface.library = shape.library;
            interface.device = shape.device;
            interface.layout = None;
            let unique = |pins: &[Pin]| {
                pins.iter()
                    .map(|pin| pin.offset)
                    .collect::<std::collections::BTreeSet<_>>()
                    .len()
                    == pins.len()
            };
            if !unique(&part.pins) || !unique(&shape.pins) {
                return Err("A macro shape cannot join or separate coincident pins.".into());
            }
            part.pins = shape.pins;
            let mapping = (0..part.pins.len()).map(Some).collect::<Vec<_>>();
            next.route_symbol_wires(&self.document, id, &mapping)?;
        }
        let body = body
            .with_macro_interface(interface)?
            .with_macro_defaults(edit.label, edit.parameters)?;
        if !body.macro_parameters().is_empty() {
            crate::spice_netlist::validate_macro_parameters(&self.document, &body)?;
        }
        next.macro_bodies.insert(id, body);
        next.validate_macro_interfaces()?;
        if !next.valid_virtual_labels() {
            return Err("The new shape would invalidate an electrical label.".into());
        }
        if next != self.document {
            self.accept_edit(next);
        }
        Ok(())
    }
}
