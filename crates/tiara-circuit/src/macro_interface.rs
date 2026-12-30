//! An instance owns its source and a visual-to-electrical pin permutation.
//! The order of the declaration is independent of symbol layout.
use crate::device_catalogue::Symbol;
use crate::schematic_document::{Document, Id, Part, Pin, Point, Rotation};
use crate::stock_components::{MACRO_PIN, MACRO_PIN_TAG};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeArchive(pub(crate) Arc<[u8]>);

impl Serialize for NativeArchive {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(&self.0))
    }
}

impl<'de> Deserialize<'de> for NativeArchive {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let bytes = STANDARD
            .decode(String::deserialize(deserializer)?)
            .map_err(serde::de::Error::custom)?;
        if bytes.is_empty() {
            return Err(serde::de::Error::custom("Empty TSC archive"));
        }
        Ok(Self(bytes.into()))
    }
}

/// New links record even an empty optional pin list. Older sources have
/// no such evidence, so they cannot safely accept a replacement file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpiceLink {
    pub optional_terminals: Vec<(String, String)>,
    /// Last explicitly selected source. Never load a path from a draft.
    pub snapshot: Option<Arc<str>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    /// Self-contained design unit. Opening a document never reads a source path.
    Vhdl {
        entity: String,
        source: Arc<str>,
    },
    Verilog {
        module: String,
        source: Arc<str>,
    },
    Spice {
        library: PathBuf,
        model: String,
        defaults: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        link: Option<SpiceLink>,
        /// None keeps a reference to the original library.
        embedded: Option<Arc<str>>,
    },
    /// Editable hierarchical block with counts in top, right, bottom, left order.
    Block {
        ports: Vec<Id>,
        counts: [usize; 4],
    },
    Schematic {
        /// IDs on the inner sheet, in terminal declaration order.
        ports: Vec<Id>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PinBinding {
    pub name: String,
    /// Zero-based index into the unmodified source declaration.
    pub terminal: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Interface {
    pub name: String,
    pub source: Source,
    pub terminals: Vec<String>,
    /// Pins in visual order.
    pub pins: Vec<PinBinding>,
    /// DDB stem for a named library. Omit for `DEVICES.DDB` and generated shapes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library: Option<String>,
    /// Device name within the chosen library, absent for generated shapes.
    pub device: Option<String>,
    /// Optional edge counts for a custom drawing of a generated symbol.
    /// The bindings still reference the original source declaration.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<[usize; 4]>,
}

fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 128 && !name.chars().any(char::is_control)
}

impl Source {
    #[must_use]
    pub const fn is_hdl(&self) -> bool {
        matches!(self, Self::Vhdl { .. } | Self::Verilog { .. })
    }
}

impl Interface {
    /// Compare the declaration before using an embedded or refreshed body.
    #[must_use]
    pub fn matches_spice(&self, signature: &tiara_format_ports::SubcircuitSignature) -> bool {
        let Source::Spice {
            model,
            defaults,
            link,
            embedded,
            ..
        } = &self.source
        else {
            return false;
        };
        signature.name == *model
            && signature.terminals == self.terminals
            && signature.defaults == *defaults
            && link.as_ref().map_or_else(
                || embedded.is_some(),
                |saved| saved.optional_terminals == signature.optional_terminals,
            )
    }

    #[must_use]
    pub fn symbol(&self) -> Symbol {
        let layout = match self.source {
            Source::Block { counts, .. } => Some(counts),
            _ => self.layout,
        };
        if let Some(counts) = layout {
            return Symbol::Block(crate::schematic_document::block::BlockSymbol {
                name: self.name.clone(),
                counts,
                pins: self.pins.iter().map(|pin| pin.name.clone()).collect(),
            });
        }
        match (&self.library, &self.device) {
            (Some(library), Some(device)) => Symbol::Stored {
                library: library.clone(),
                device: device.clone(),
            },
            (None, Some(device)) => Symbol::Default(device.clone()),
            (None, None) => {
                Symbol::Automatic(self.pins.iter().map(|pin| pin.name.clone()).collect())
            }
            (Some(_), None) => Symbol::Unresolved,
        }
    }

    fn validate_pins(&self) -> Result<BTreeSet<String>, &'static str> {
        if !valid_name(&self.name) || self.device.as_ref().is_some_and(|s| !valid_name(s)) {
            return Err("Choose a valid macro and symbol name.");
        }
        let count = self.terminals.len();
        if !(1..=512).contains(&count) || self.pins.len() != count {
            return Err("Choose a symbol with one pin per terminal (1 to 512 terminals).");
        }
        let mut names = BTreeSet::new();
        for name in &self.terminals {
            let key = if matches!(self.source, Source::Verilog { .. }) {
                name.clone()
            } else {
                name.to_ascii_lowercase()
            };
            if !valid_name(name) || !names.insert(key) {
                return Err("The macro requires unique, nonempty source terminal names.");
            }
        }
        self.validate_layout()?;
        let mut assigned = vec![false; count];
        for pin in &self.pins {
            if !valid_name(&pin.name) {
                return Err("Enter a display name for each pin.");
            }
            if pin.terminal >= count || std::mem::replace(&mut assigned[pin.terminal], true) {
                return Err("Assign each source terminal exactly once.");
            }
        }
        Ok(names)
    }

    /// # Errors
    /// Reports incomplete or ambiguous pin associations before a macro is
    /// saved, restored or offered for placement.
    pub fn validate(&self, body: &Document) -> Result<(), &'static str> {
        let mut names = self.validate_pins()?;
        let count = self.terminals.len();
        match &self.source {
            Source::Verilog { module, source } => {
                if !body.parts().is_empty() || !body.wires().is_empty() {
                    return Err("A Verilog macro cannot also contain schematic components.");
                }
                self.verilog_ports(module, source)?;
            }
            Source::Vhdl { entity, source } => {
                if !body.parts().is_empty() || !body.wires().is_empty() {
                    return Err("A VHDL macro cannot also contain schematic components.");
                }
                self.vhdl_ports(entity, source)?;
            }
            Source::Spice {
                library,
                model,
                embedded,
                link,
                ..
            } => {
                if library.as_os_str().is_empty()
                    || !valid_name(model)
                    || embedded
                        .as_ref()
                        .is_some_and(|s| s.is_empty() || s.contains('\0'))
                {
                    return Err("The macro is missing a valid SPICE source.");
                }
                if let Some(link) = link {
                    if embedded.is_some() {
                        return Err("A linked macro cannot have a separate embedded library.");
                    }
                    self.validate_link(link, model, &mut names)?;
                }
                if !body.parts().is_empty() || !body.wires().is_empty() {
                    return Err("A SPICE macro cannot also contain schematic components.");
                }
            }
            Source::Schematic { ports } | Source::Block { ports, .. } => {
                if matches!(self.source, Source::Block { .. }) {
                    if self.device.is_some()
                        || self
                            .pins
                            .iter()
                            .enumerate()
                            .any(|(i, pin)| pin.terminal != i || pin.name != self.terminals[i])
                    {
                        return Err("The block terminal assignments do not match its symbol.");
                    }
                    let Symbol::Block(block) = self.symbol() else {
                        return Err("Missing block symbol.");
                    };
                    block.drawing()?;
                    let valid = body
                        .parts()
                        .iter()
                        .filter(|p| p.kind == "BlockPin")
                        .all(|part| {
                            part.pins.len() == 1
                                && part.pins[0].name == part.label
                                && part.pins[0].offset
                                    == crate::schematic_document::Point::new(0, 0)
                        });
                    if !valid
                        || body.parts().iter().filter(|p| p.kind == "BlockPin").count() != count
                    {
                        return Err("An inner block terminal changed.");
                    }
                }
                let actual = body.macro_ports();
                for part in body.parts().iter().filter(|part| !part.hidden) {
                    if body.native_component_class(part.id) == Some(MACRO_PIN_TAG)
                        && (part.kind != "MacroPin"
                            || !matches!(part.pins.as_slice(), [pin] if pin.offset == Point::new(0, 0)))
                    {
                        return Err("A native Macro Pin must have one contact at its origin.");
                    }
                }
                if ports.len() != count
                    || actual.len() != count
                    || !ports
                        .iter()
                        .zip(&self.terminals)
                        .eq(actual.iter().map(|(id, name)| (id, name)))
                {
                    return Err("The schematic macro pins changed. Rebuild the terminal mapping.");
                }
            }
        }
        Ok(())
    }

    fn verilog_ports(
        &self,
        module: &str,
        source: &str,
    ) -> Result<Vec<tiara_format_verilog::Direction>, &'static str> {
        use tiara_format_verilog::{Design, Direction};
        if !valid_name(module) || source.len() > 256 * 1024 || source.contains('\0') {
            return Err("Use a named Verilog module and up to 256 KiB of source.");
        }
        let design = Design::parse(source.as_bytes()).map_err(|_| "Invalid Verilog design.")?;
        let [unit] = design.modules() else {
            return Err("A Verilog macro needs exactly one module.");
        };
        if !design.includes().is_empty()
            || unit.analog
            || unit
                .ports
                .iter()
                .any(|port| port.electrical || port.direction == Direction::InOut)
        {
            return Err("Use a standalone digital Verilog module with input and output ports.");
        }
        let mut directions = Vec::new();
        let mut saved = self.terminals.iter();
        for port in &unit.ports {
            for name in port
                .terminal_names()
                .map_err(|_| "Invalid Verilog port range.")?
            {
                if saved.next() != Some(&name) {
                    return Err(
                        "Verilog port order or bit range differs from the saved macro interface.",
                    );
                }
                directions.push(port.direction);
            }
        }
        if module != unit.name || saved.next().is_some() {
            return Err("Verilog module or port order differs from the saved macro interface.");
        }
        Ok(directions)
    }

    fn vhdl_ports(
        &self,
        entity: &str,
        source: &str,
    ) -> Result<Vec<tiara_format_vhdl::Mode>, &'static str> {
        use tiara_format_vhdl::{Design, Unit};
        if !valid_name(entity) || source.len() > 256 * 1024 || source.contains('\0') {
            return Err("Use a named VHDL entity and up to 256 KiB of source.");
        }
        let design = Design::parse(source.as_bytes()).map_err(|_| "Invalid VHDL design.")?;
        let [
            Unit::Entity { name, ports, .. },
            Unit::Architecture { entity: target, .. },
        ] = design.units()
        else {
            return Err("A VHDL macro needs one entity followed by its architecture.");
        };
        let mut modes = Vec::new();
        let mut saved = self.terminals.iter();
        for port in ports {
            for terminal in port
                .terminal_names()
                .map_err(|_| "Invalid VHDL port range.")?
            {
                if !saved
                    .next()
                    .is_some_and(|pin| terminal.eq_ignore_ascii_case(pin))
                {
                    return Err(
                        "VHDL port order or bit range differs from the saved macro interface.",
                    );
                }
                modes.push(port.mode);
            }
        }
        if !entity.eq_ignore_ascii_case(name)
            || !name.eq_ignore_ascii_case(target)
            || saved.next().is_some()
        {
            return Err("VHDL entity or port order differs from the saved macro interface.");
        }
        Ok(modes)
    }

    pub(crate) fn replace_hdl(&mut self, replacement: Arc<str>) -> Result<(), &'static str> {
        self.source = match &self.source {
            Source::Vhdl { entity, source } => {
                if self.vhdl_ports(entity, source)? != self.vhdl_ports(entity, &replacement)? {
                    return Err("The VHDL port directions changed. Create a new macro.");
                }
                Source::Vhdl {
                    entity: entity.clone(),
                    source: replacement,
                }
            }
            Source::Verilog { module, source } => {
                if self.verilog_ports(module, source)?
                    != self.verilog_ports(module, &replacement)?
                {
                    return Err("The Verilog port directions changed. Create a new macro.");
                }
                Source::Verilog {
                    module: module.clone(),
                    source: replacement,
                }
            }
            _ => return Err("Only an HDL macro can accept replacement HDL source."),
        };
        Ok(())
    }

    fn validate_link(
        &self,
        link: &SpiceLink,
        model: &str,
        names: &mut BTreeSet<String>,
    ) -> Result<(), &'static str> {
        for (pin, node) in &link.optional_terminals {
            if !valid_name(pin) || !valid_name(node) || !names.insert(pin.to_ascii_lowercase()) {
                return Err("Invalid or duplicate optional SPICE terminal.");
            }
        }
        if let Some(source) = &link.snapshot {
            let selected = tiara_format_spice_library::body::select(source, model)
                .map_err(|_| "Invalid linked SPICE snapshot.")?;
            if !self.matches_spice(&selected.root().signature) {
                return Err("Linked SPICE declaration differs from the saved interface.");
            }
        }
        Ok(())
    }

    fn validate_layout(&self) -> Result<(), &'static str> {
        if self.library.as_ref().is_some_and(|library| {
            self.device.is_none()
                || !crate::symbol_library::valid_library_stem(library)
                || library.eq_ignore_ascii_case(crate::symbol_library::DEFAULT_LIBRARY)
        }) {
            return Err("Choose a device in a valid named symbol library.");
        }
        if self.layout.is_some() {
            if self.device.is_some() || matches!(self.source, Source::Block { .. }) {
                return Err("The macro has conflicting symbol layouts.");
            }
            if let Symbol::Block(block) = self.symbol() {
                block.drawing()?;
                let mut labels = BTreeSet::new();
                if block
                    .pins
                    .iter()
                    .any(|label| !labels.insert(label.to_lowercase()))
                {
                    return Err("Use unique pin names on the custom macro symbol.");
                }
            }
        }
        Ok(())
    }

    #[must_use]
    pub fn matches_pins(&self, pins: &[Pin]) -> bool {
        if (self.layout.is_some() || matches!(self.source, Source::Block { .. }))
            && let Symbol::Block(block) = self.symbol()
        {
            return block.drawing().is_ok_and(|drawing| drawing.pins == pins);
        }
        self.pins
            .iter()
            .map(|p| &p.name)
            .eq(pins.iter().map(|p| &p.name))
    }

    /// Convert connections in visual order into the order expected by the body.
    /// # Errors
    /// Returns an error when the supplied connections or pin map are incomplete.
    pub fn in_terminal_order<'a, T>(
        &self,
        connections: &'a [T],
    ) -> Result<Vec<&'a T>, &'static str> {
        let mut result = vec![None; self.terminals.len()];
        if connections.len() != result.len() || self.pins.len() != result.len() {
            return Err("The number of macro connections changed.");
        }
        for (binding, value) in self.pins.iter().zip(connections) {
            let slot = result
                .get_mut(binding.terminal)
                .ok_or("Unknown macro terminal.")?;
            *slot = Some(value);
        }
        result
            .into_iter()
            .collect::<Option<_>>()
            .ok_or("Incomplete macro pin mapping.")
    }
}

// FUN_019a1fb0 and FUN_019a2010 order contacts by side (right, top,
// left, bottom), then along that side. A mirror reverses the side.
fn native_order(part: &Part) -> (u8, i32) {
    let (side, coordinate) = match part.rotation {
        Rotation::None => (0, part.at.y),
        Rotation::ThreeQuarters => (1, part.at.x),
        Rotation::Half => (2, part.at.y),
        Rotation::Quarter => (3, part.at.x),
    };
    (side ^ (u8::from(part.mirrored) << 1), coordinate)
}

impl Document {
    /// Exact TSC selected in the wizard, independent of later draft edits.
    #[must_use]
    pub fn native_macro_archive(&self) -> Option<&[u8]> {
        self.native_macro_archive
            .as_ref()
            .map(|archive| archive.0.as_ref())
    }

    /// Only actual macro-pin components define exported ports. Ordinary
    /// jumpers can have identical labels and must stay internal.
    #[must_use]
    pub fn macro_ports(&self) -> Vec<(Id, String)> {
        let mut ports: Vec<_> = self
            .parts()
            .iter()
            .filter(|part| !part.hidden)
            .filter(|part| {
                self.native_component_class(part.id).map_or_else(
                    || {
                        part.kind == "BlockPin"
                            || part.registry.as_ref().is_some_and(|r| {
                                r.code == i32::from(MACRO_PIN)
                                    && r.id.eq_ignore_ascii_case("id_component_macro_pin")
                                    && r.handler.eq_ignore_ascii_case("TMacroPin")
                            })
                    },
                    |tag| tag == MACRO_PIN_TAG,
                )
            })
            .collect();
        if ports
            .iter()
            .all(|p| self.native_component_class(p.id) == Some(MACRO_PIN_TAG))
        {
            ports.sort_by_key(|part| native_order(part));
        }
        ports.into_iter().map(|p| (p.id, p.label.clone())).collect()
    }
}

#[cfg(test)]
#[path = "macro_interface_tests.rs"]
mod tests;
