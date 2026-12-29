//! Project the electrical schematic into physical package and pad identities.
//! A pad on a component but absent from all nets is unconnected.
use std::collections::{BTreeMap, BTreeSet};

use crate::{
    device_catalogue::Symbol,
    library_symbol,
    macro_interface::Source,
    schematic_document::{Document, Id, Part},
};
use connections::{Node, Terminals, Wiring};
use packages::Packages;

mod connections;
mod packages;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board {
    pub parts: Vec<Component>,
    pub nets: Vec<Net>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Component {
    pub reference: String,
    pub value: String,
    pub footprint: String,
    pub pads: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Net {
    pub name: String,
    pub pads: Vec<Pad>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pad {
    pub reference: String,
    pub number: String,
}

/// Resolve physical pads without guessing footprint or catalogue assignments.
///
/// Native selections must be looked up against the matching package definition,
/// including its unit and saved swaps. Each returned row is a logical terminal
/// in drawing order and lists its physical pad numbers.
///
/// # Errors
/// Returns an error for unsupported wiring, unresolved packages, ambiguous
/// ownership, or a physical pad assigned to two different electrical nets.
pub fn project(
    doc: &Document,
    mut lookup: impl FnMut(&Document, &Part) -> Result<Vec<Vec<String>>, String>,
) -> Result<Board, String> {
    if !library_symbol::valid(doc) {
        return Err(
            "Check embedded symbol connections and package ownership before PCB export.".into(),
        );
    }
    doc.validate_macro_interfaces()?;
    let mut state = Projection::default();
    state.scope(doc, &BTreeMap::new(), &mut lookup)?;
    if state.parts.is_empty() {
        return Err("There are no physical PCB components to export.".into());
    }
    let nets = state.wiring.finish(&state.parts, state.assignments)?;
    Ok(Board {
        parts: state.parts,
        nets,
    })
}

type Assignments = BTreeMap<(usize, String), Vec<Node>>;

#[derive(Default)]
struct Projection {
    wiring: Wiring,
    parts: Vec<Component>,
    references: BTreeSet<String>,
    assignments: Assignments,
}

impl Projection {
    fn scope(
        &mut self,
        doc: &Document,
        ports: &BTreeMap<Id, Option<Node>>,
        lookup: &mut impl FnMut(&Document, &Part) -> Result<Vec<Vec<String>>, String>,
    ) -> Result<(), String> {
        // IDs, labels and imported project rails belong to this instance.
        // Only explicitly mapped ports and TIARA ground cross scopes.
        let mut packages = Packages::default();
        let terminals = self.wiring.terminals(doc)?;
        for (&id, &external) in ports {
            let Some([internal]) = terminals.get(&id).map(Vec::as_slice) else {
                return Err("A macro port must have one electrical terminal.".into());
            };
            if let (Some(a), Some(b)) = (external, *internal) {
                self.wiring.join(a, b);
            }
        }
        for part in doc.parts() {
            if part.hidden || ports.contains_key(&part.id) {
                continue;
            }
            if let Some(body) = doc.macro_body(part.id) {
                let connections = bindings(body, part, &terminals)?;
                self.scope(body, &connections, lookup)
                    .map_err(|why| format!("{} / {why}", part.label))?;
                continue;
            }
            if connections::marker(doc, part) || crate::draft_symbols::is_bench_instrument(part) {
                continue;
            }
            let pins = terminals
                .get(&part.id)
                .ok_or("Missing terminal identities.")?;
            packages
                .place(self, doc, part, pins, lookup)
                .map_err(|why| format!("{} ({}): {why}", part.label, part.kind))?;
        }
        Ok(())
    }
}

fn bindings(
    body: &Document,
    part: &Part,
    terminals: &Terminals,
) -> Result<BTreeMap<Id, Option<Node>>, String> {
    let interface = body.macro_interface().ok_or_else(|| {
        format!(
            "{} has no verified schematic macro port mapping.",
            part.label
        )
    })?;
    let ports = match &interface.source {
        Source::Schematic { ports } | Source::Block { ports, .. } => ports,
        Source::Vhdl { .. } | Source::Verilog { .. } => {
            return Err(format!(
                "{} is a digital HDL model without a physical PCB assignment.",
                part.label
            ));
        }
        Source::Spice { .. } => {
            return Err(format!(
                "{} is a SPICE model without a physical PCB assignment.",
                part.label
            ));
        }
    };
    let pins = terminals.get(&part.id).ok_or("Missing macro pins.")?;
    let ordered = interface.in_terminal_order(pins)?;
    Ok(ports
        .iter()
        .copied()
        .zip(ordered.into_iter().copied())
        .collect())
}

fn library(part: &Part) -> Option<&Symbol> {
    part.catalogue.as_ref().map(|identity| &identity.symbol)
}

#[cfg(test)]
mod tests;
