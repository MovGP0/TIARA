//! Resolving analysis annotations against the existing SPICE nodes.

use std::collections::BTreeMap;

use super::number_the_nodes;
use crate::netlist::{self, Net};
use crate::schematic_document::{Document, Note, NoteKind, Point, WireKind};

/// A marker's signal and reference in terminal order, using SPICE node names.
#[derive(Debug, PartialEq, Eq)]
pub struct AnalysisMarkerNodes<'a> {
    pub note: &'a Note,
    pub signal: String,
    pub reference: String,
}

/// Resolves markers of the selected kind in sheet order without changing the circuit.
///
/// # Errors
/// Names a marker with a missing, disconnected, or ambiguous terminal. A
/// single-anchor marker from an older draft has no reference to resolve.
pub fn analysis_marker_nodes(
    document: &Document,
    kind: NoteKind,
) -> Result<Vec<AnalysisMarkerNodes<'_>>, String> {
    let nets = netlist::nets(document);
    let numbers = number_the_nodes(document, &nets);
    resolve_marker_nodes(document, kind, &nets, &numbers)
}

pub(super) fn resolve_marker_nodes<'a>(
    document: &'a Document,
    kind: NoteKind,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
) -> Result<Vec<AnalysisMarkerNodes<'a>>, String> {
    let prefix = match kind {
        NoteKind::Input => "Input marker",
        NoteKind::Output => "Output marker",
        NoteKind::Text => return Ok(Vec::new()),
    };
    document
        .notes()
        .iter()
        .filter(|note| note.kind == kind)
        .map(|note| {
            let label = if note.text.trim().is_empty() {
                format!("{prefix} #{}", note.id.number())
            } else {
                format!("{prefix} {}", note.text)
            };
            let marker = note
                .marker
                .ok_or_else(|| format!("{label} has no reference terminal."))?;
            let resolve = |terminal, at: Point| {
                terminal_node(document, nets, numbers, at, !note.rounded_native_terminals).map_err(
                    |error| {
                        format!(
                            "{label} {terminal} terminal at ({}, {}) {error}.",
                            at.x, at.y
                        )
                    },
                )
            };
            // FUN_01997220 registers both type-6 terminals. FUN_017BD810 and
            // FUN_017BD830 store and read each terminal's node independently.
            Ok(AnalysisMarkerNodes {
                note,
                signal: resolve("signal", note.at)?,
                reference: resolve("reference", marker.reference)?,
            })
        })
        .collect()
}

fn terminal_node(
    document: &Document,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
    at: Point,
    grid_marker: bool,
) -> Result<String, &'static str> {
    // The marker can lie inside an existing wire. Use that wire's net
    // without adding a junction or borrowing the net of a crossing wire.
    let mut candidates = document
        .wires()
        .iter()
        .filter(|wire| wire.kind == WireKind::Wire && netlist::on_segment(at, wire.from, wire.to))
        .filter_map(|wire| nets.iter().find(|net| net.holds(wire.from)))
        .map(|net| net.number);
    let net = candidates
        .next()
        .or_else(|| {
            if grid_marker {
                nets.iter()
                    .find(|net| net.is_contact(at))
                    .map(|net| net.number)
            } else {
                None
            }
        })
        .ok_or("is not connected to a wire")?;
    if candidates.any(|other| other != net) {
        return Err("lies on more than one circuit net");
    }
    numbers.get(&net).cloned().ok_or("has no SPICE node")
}
