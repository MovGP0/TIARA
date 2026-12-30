use std::collections::BTreeMap;

use serde::Serialize;
use tiara_circuit::schematic_document::Document;
use tiara_simulation::digital_solver;
use tiara_simulation::digital_solver::timing::{self, Transition, Waveforms};

use super::Editor;
use crate::ComponentLibrary;

#[derive(Debug, Serialize)]
pub struct DigitalNode {
    pub net: u32,
    pub name: String,
    pub input: bool,
    pub at: Option<tiara_circuit::schematic_document::Point>,
    pub edges: Vec<Transition>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DigitalPage {
    pub nodes: Vec<DigitalNode>,
    pub next_ps: Option<u64>,
}

#[derive(Debug, Serialize)]
pub struct DigitalReport {
    pub gates: usize,
    pub nets: BTreeMap<u32, bool>,
    pub passes: usize,
    pub text: String,
}

impl Editor {
    /// Return the first page of event streams for a step-by-step session. Manual
    /// input edits are scoped to this request and never written to the sheet.
    ///
    /// # Errors
    /// Rejects stale sheets, unsupported devices and ambiguous connectivity.
    pub fn digital_steps(
        &self,
        library: &ComponentLibrary,
        owner: &str,
        changes: &Waveforms,
    ) -> Result<Vec<DigitalNode>, String> {
        self.digital_step_page(library, owner, changes, 0)
            .map(|page| page.nodes)
    }

    /// Get each net's level at the requested time and the next events.
    ///
    /// # Errors
    /// Rejects stale sessions, invalid times, unknown devices and ambiguous drivers.
    pub fn digital_step_page(
        &self,
        library: &ComponentLibrary,
        owner: &str,
        changes: &Waveforms,
        start_ps: u64,
    ) -> Result<DigitalPage, String> {
        self.digital_step_page_with_mode(library, owner, changes, start_ps, false)
    }

    /// Rebuild the event stream with the selected component delays.
    ///
    /// # Errors
    /// Rejects stale sessions, invalid stimuli and unsupported circuits.
    pub fn digital_step_page_with_mode(
        &self,
        library: &ComponentLibrary,
        owner: &str,
        changes: &Waveforms,
        start_ps: u64,
        ideal: bool,
    ) -> Result<DigitalPage, String> {
        if self.interactive_owner() != owner {
            return Err("The active schematic changed. Restart Digital Step-by-Step.".into());
        }
        let document = self.sheet.document();
        let classes = library.logic_classes(document)?;
        let mut result = timing::step_sequence_with_mode(
            document,
            &|kind| classes.get(kind).cloned(),
            changes,
            start_ps,
            ideal,
        )?;
        let mut nodes = Vec::new();
        for net in tiara_circuit::netlist::nets(document) {
            let Some(edges) = result.nets.remove(&net.number) else {
                continue;
            };
            let Some(&at) = net.places.first() else {
                continue;
            };
            let driver = result.inputs.get(&net.number);
            let name = result
                .lanes
                .iter()
                .find(|lane| lane.net == net.number)
                .map(|lane| &lane.name)
                .or(driver)
                .cloned()
                .unwrap_or_else(|| net.name());
            nodes.push(DigitalNode {
                net: net.number,
                name,
                input: driver.is_some(),
                at: Some(at),
                edges,
            });
        }
        // Inner inputs are editable, but their drawing coordinates belong to
        // another sheet. Only place level badges on the visible circuit.
        for (net, name) in result.inputs {
            if let Some(edges) = result.nets.remove(&net) {
                nodes.push(DigitalNode {
                    net,
                    name,
                    input: true,
                    at: None,
                    edges,
                });
            }
        }
        Ok(DigitalPage {
            nodes,
            next_ps: result.next_ps,
        })
    }

    /// Static logic settling for callers that only need the final state.
    /// # Errors
    /// Reports missing gates, ambiguous wiring, identity changes and oscillation.
    pub fn digital_timing(&self, library: &ComponentLibrary) -> Result<DigitalReport, String> {
        let classes = library
            .logic_classes(self.sheet.document())
            .map_err(|why| format!("Cannot run: {why}"))?;
        let gates =
            digital_solver::wired(self.sheet.document(), &|kind| classes.get(kind).cloned())
                .map_err(|why| format!("Cannot run: {why}"))?;
        validate_connections(self.sheet.document(), &gates)
            .map_err(|why| format!("Cannot run: {why}"))?;
        let result = digital_solver::settle(&gates, &BTreeMap::new())
            .map_err(|why| format!("Cannot run: {why}"))?;
        Ok(DigitalReport {
            text: format!(
                "{} gates settled over {} nets in {} goes",
                gates.len(),
                result.nets.len(),
                result.goes
            ),
            gates: gates.len(),
            nets: result.nets,
            passes: result.goes,
        })
    }
}

fn validate_connections(
    document: &Document,
    gates: &[digital_solver::Wired],
) -> Result<(), String> {
    let nets = tiara_circuit::netlist::nets(document);
    let mut outputs = std::collections::BTreeSet::new();
    let mut used = std::collections::BTreeSet::new();
    for gate in gates {
        if !outputs.insert(gate.output) {
            return Err(format!("N{} has multiple gate outputs.", gate.output));
        }
        used.insert(gate.output);
        used.extend(&gate.inputs);
    }
    // Static settling has no bus resolver. A scalar wire can end on
    // a bus without sharing the bus's electrical net.
    let trunks: Vec<_> = document
        .wires()
        .iter()
        .filter(|wire| wire.kind == tiara_circuit::schematic_document::WireKind::Bus)
        .collect();
    let taps: std::collections::BTreeSet<_> =
        tiara_circuit::netlist::scalar_wire_endpoints(document.wires())
            .filter_map(|(_, at)| {
                trunks
                    .iter()
                    .any(|bus| tiara_circuit::netlist::on_segment(at, bus.from, bus.to))
                    .then_some(at)
            })
            .collect();
    for net in nets.iter().filter(|net| used.contains(&net.number)) {
        if net.is_a_bus || net.places.iter().any(|at| taps.contains(at)) {
            return Err(format!(
                "N{}: static gates cannot perform digital bus expansion. Use Digital Timing Analysis with a bus output.",
                net.number
            ));
        }
    }
    for part in document
        .parts()
        .iter()
        .filter(|part| !part.hidden && !gates.iter().any(|gate| gate.part == part.id))
    {
        let connected: Vec<_> = part
            .pin_places()
            .iter()
            .filter_map(|(_, at)| {
                nets.iter()
                    .find(|net| net.holds(*at) && used.contains(&net.number))
                    .map(|net| net.number)
            })
            .collect();
        if connected.is_empty() {
            continue;
        }
        let reference = tiara_circuit::spice_netlist::is_reference(document, part);
        if (document.is_power_marker(part) || reference)
            && (!reference || connected.iter().all(|net| !outputs.contains(net)))
        {
            continue;
        }
        return Err(format!(
            "{}: Digital Timing Analysis cannot use this component on a gate net.",
            part.label
        ));
    }
    Ok(())
}

#[cfg(test)]
#[path = "digital_tests.rs"]
pub(super) mod tests;
