//! Putting a drawn sheet through the recovered electrical rules check.
//!
//! [`crate::electrical_rules`] is the original's own check, recovered
//! whole: the floating and grounded rules, the pairwise matrix, the
//! unconnected wires, the single jumpers, the duplicate names. What it
//! never had was anything to check. It takes an [`ErcSchematic`] of nodes
//! and pins, and the port had no nets to build one from.
//!
//! It has now. [`crate::netlist`] says what is joined to what and which pin
//! of which part is on each net, so this turns a [`Document`] into the
//! shape the check reads.
//!
//! `Analysis > ERC...` is the first of the forty-three analysis commands
//! that can be answered without a solver, because a rules check is about
//! how a circuit is drawn rather than about what it does.
//!
//! Known passive terminals and validated gate input/output pins receive their
//! electrical types. Other pins keep the neutral matrix type, and the report
//! names the incomplete classifications. Pin names never supply a guessed type.

use crate::electrical_rules::{
    CheckReport, ElectricalRulesSettings, ErcComponent, ErcNode, ErcPin, ErcSchematic, ErcWire,
    Finding, FindingSeverity, ObjectId, PageId, PinElectricalType, ResultRow, ResultTarget,
    check_with_findings,
};
use crate::netlist;
use crate::schematic_document::{Document, Id, Part};
use crate::spice_netlist::is_ground;
use tiara_circuit::library_symbol;

mod power;

/// The mode the original passes for a check asked for by hand.
pub const BY_HAND: u8 = crate::electrical_rules::MANUAL_RECHECK_MODE;

/// Turns a sheet into the shape the recovered check reads.
///
/// A net becomes a node carrying one pin per logical endpoint. A node is
/// grounded when a ground part sits on it, and floating when nothing but
/// one pin is there.
#[must_use]
pub fn schematic_of(document: &Document) -> ErcSchematic {
    schematic_with_classes(document, &|kind| Some(kind.to_owned()))
}

/// Builds the ERC input using registry class identities supplied by the host.
#[must_use]
pub fn schematic_with_classes(
    document: &Document,
    class_of: &impl Fn(&str) -> Option<String>,
) -> ErcSchematic {
    schematic_on_nets(document, class_of, &netlist::nets(document))
}

// Ordinary bonds and stacks count as one logical endpoint in the ERC matrix.
// An unused bond instead reports every wired land by its own pad number.
fn erc_endpoint(part: &Part, pin: &str, net: &netlist::Net, leader: Option<(Id, &str)>) -> bool {
    if let Some(body) = library_symbol::embedded(part) {
        if body.is_stack_companion(pin) {
            return false;
        }
        if body.bonds.iter().flatten().any(|pad| pad == pin)
            && body
                .terminal(pin)
                .is_some_and(|p| p.electrical == "no_connect")
        {
            return part
                .pin_places()
                .into_iter()
                .any(|(name, at)| name == pin && net.has_wire_at(at));
        }
    }
    !leader.is_some_and(|(id, pad)| net.pins.iter().any(|(i, n)| *i == id && n == pad))
}

fn schematic_on_nets(
    document: &Document,
    class_of: &impl Fn(&str) -> Option<String>,
    nets: &[netlist::Net],
) -> ErcSchematic {
    let grounded_nets: Vec<u32> = document
        .parts()
        .iter()
        .filter(|part| !part.hidden && ground_part(document, part, class_of))
        .flat_map(|part| {
            nets.iter()
                .filter(|net| net.parts.contains(&part.id))
                .map(|net| net.number)
        })
        .collect();

    let bonds = netlist::internal_bonds(document);
    let leaders: std::collections::BTreeMap<_, _> = bonds
        .iter()
        .flat_map(|group| group.iter().skip(1).map(|pad| (*pad, group[0])))
        .collect();
    let nodes: Vec<ErcNode> = nets
        .iter()
        .map(|net| {
            let pins: Vec<ErcPin> = net
                .pins
                .iter()
                .filter_map(|(part, pin)| {
                    let item = document.parts().iter().find(|item| item.id == *part);
                    let leader = leaders.get(&(*part, pin.as_str())).copied();
                    if item.is_some_and(|p| !erc_endpoint(p, pin, net, leader)) {
                        return None;
                    }
                    Some(ErcPin {
                        name: format!("{}.{pin}", called(document, *part)),
                        electrical_type: item
                            .and_then(|item| pin_type(document, item, pin, class_of))
                            .unwrap_or(PinElectricalType::Passive),
                        target: target_for(*part),
                    })
                })
                .collect();
            ErcNode {
                name: net.name(),
                floating: pins.len() < 2 && !grounded_nets.contains(&net.number),
                grounded: grounded_nets.contains(&net.number),
                pins,
            }
        })
        .collect();

    // A part is a component the check knows by its label, so that two
    // parts called the same thing are caught.
    let components: Vec<ErcComponent> = document
        .parts()
        .iter()
        .filter(|part| !part.hidden && !ground_part(document, part, class_of))
        .map(|part| ErcComponent {
            identifier: part.label.clone(),
            single_jumper: false,
            target: target_for(part.id),
        })
        .collect();

    // A wire is joined when both its ends are on a net, which after the
    // netlist has run they always are - so what this catches is a part
    // whose pins reach nothing, through the node rules above.
    let wires: Vec<ErcWire> = document
        .wires()
        .iter()
        .enumerate()
        .map(|(at, wire)| ErcWire {
            name: format!("W{}", at + 1),
            connected: nets.iter().any(|net| net.holds(wire.from))
                && nets.iter().any(|net| net.holds(wire.to)),
            target: ResultTarget {
                page: PageId(0),
                object: ObjectId(u64::from(wire.id.number())),
                text_identifier: None,
            },
        })
        .collect();

    ErcSchematic {
        initialization_status: 1,
        detailed_checks_available: true,
        connectivity_source: nodes,
        connectivity_cache: Vec::new(),
        wires,
        components,
        nested_schematics: Vec::new(),
        engine_messages: Vec::new(),
    }
}

/// Runs the check over a sheet and gives what it found.
#[must_use]
pub fn check(document: &Document, settings: &ElectricalRulesSettings) -> CheckReport {
    check_with_classes(document, settings, &|kind| Some(kind.to_owned()))
}

/// Checks known types and reports every unresolved classification explicitly.
#[must_use]
pub fn check_with_classes(
    document: &Document,
    settings: &ElectricalRulesSettings,
    class_of: &impl Fn(&str) -> Option<String>,
) -> CheckReport {
    let nets = netlist::nets(document);
    let mut schematic = schematic_on_nets(document, class_of, &nets);
    let mut findings = power::findings(document, &nets, class_of);
    let bonds = netlist::internal_bonds(document);
    for (id, number) in nets.iter().filter(|n| n.is_a_bus).flat_map(|n| &n.pins) {
        if bonds
            .iter()
            .flatten()
            .any(|(part, pad)| part == id && pad == number)
        {
            findings.push((
                FindingSeverity::Error,
                format!(
                    "{} pad {number} has an internal connection and requires a scalar wire",
                    called(document, *id)
                ),
                vec![target_for(*id)],
            ));
        }
    }
    check_no_connect_pads(&mut schematic, &mut findings);
    let mut report = check_with_findings(&mut schematic, settings, findings);
    let mut unknown = Vec::new();
    let mut targets = Vec::new();
    for part in document.parts().iter().filter(|part| !part.hidden) {
        if part.pins.is_empty() {
            unknown.push(format!("{} (no pin metadata)", part.label));
            targets.push(target_for(part.id));
        }
        for pin in &part.pins {
            if pin_type(document, part, &pin.name, class_of).is_none() {
                unknown.push(format!("{}.{}", part.label, pin.name));
                targets.push(target_for(part.id));
            }
        }
    }
    if !unknown.is_empty() {
        report.rows.push(ResultRow {
            message: format!(
                "Pin compatibility checks are incomplete; unknown pin types: {}",
                unknown.join(", ")
            ),
            metadata: Some("coverage".to_owned()),
            targets,
        });
    }
    report
}

// In the document adapter only a declared library no_connect pad maps
// to Unconnected. Its presence on a net is itself the fault. The native
// matrix uses the same index to describe a missing peer on an ordinary pin.
fn check_no_connect_pads(schematic: &mut ErcSchematic, findings: &mut Vec<Finding>) {
    schematic.connectivity_source.retain_mut(|node| {
        let before = node.pins.len();
        node.pins.retain(|pin| {
            if pin.electrical_type != PinElectricalType::Unconnected {
                return true;
            }
            findings.push((
                FindingSeverity::Error,
                format!("{} must remain unconnected", pin.name),
                vec![pin.target.clone()],
            ));
            false
        });
        if node.pins.len() == before {
            return true;
        }
        // A wire stub on an NC pad needs only the targeted error. Other
        // pins on this net still need their own connectivity checks.
        node.floating = node.pins.len() == 1 && !node.grounded;
        !node.pins.is_empty()
    });
}

fn pin_type(
    document: &Document,
    part: &Part,
    pin: &str,
    class_of: &impl Fn(&str) -> Option<String>,
) -> Option<PinElectricalType> {
    if document.is_power_marker(part) && tiara_circuit::draft_symbols::power_marker(part) {
        return Some(PinElectricalType::Power);
    }
    if let Some(body) = library_symbol::embedded(part) {
        let pad = body.terminal(pin)?;
        return match pad.electrical.as_str() {
            "input" => Some(PinElectricalType::Input),
            "output" => Some(PinElectricalType::Output),
            "bidirectional" => Some(PinElectricalType::Bidirectional),
            "power_in" | "power_out" => Some(PinElectricalType::Power),
            "passive" => Some(PinElectricalType::Passive),
            "tri_state" => Some(PinElectricalType::ThreeState),
            "open_collector" => Some(PinElectricalType::OpenCollector),
            "open_emitter" => Some(PinElectricalType::OpenEmitter),
            "no_connect" => Some(PinElectricalType::Unconnected),
            _ => None,
        };
    }
    let class = part_class(document, part, class_of);
    if is_ground(&class)
        || class == "TGnd"
        || matches!(
            class.as_str(),
            "R" | "C" | "L" | "TResistor" | "TCapacitor" | "TInductor"
        )
    {
        return Some(PinElectricalType::Passive);
    }
    let gate = crate::logic_gate::of_class(&class)?;
    if part.pins.len() != gate.inputs + 1 {
        return None;
    }
    let facings: Vec<_> = part.pins.iter().map(|pin| pin.facing).collect();
    let output = crate::logic_gate::output_pin(&facings)?;
    let index = part.pins.iter().position(|item| item.name == pin)?;
    if part.pins.iter().filter(|item| item.name == pin).count() != 1 {
        return None;
    }
    Some(if index == output {
        PinElectricalType::Output
    } else {
        PinElectricalType::Input
    })
}

fn ground_part(
    document: &Document,
    part: &Part,
    class_of: &impl Fn(&str) -> Option<String>,
) -> bool {
    if document.is_power_marker(part) {
        return library_symbol::power_ground(part);
    }
    let class = part_class(document, part, class_of);
    is_ground(&class) || class == "TGnd"
}

fn part_class(
    document: &Document,
    part: &Part,
    class_of: &impl Fn(&str) -> Option<String>,
) -> String {
    if let Some(class) = document.native_component_class(part.id) {
        return crate::stock_components::kind_for_native_tag(class)
            .unwrap_or("")
            .to_owned();
    }
    if let Some(registry) = &part.registry {
        return registry.handler.clone();
    }
    if part.catalogue.is_some() {
        return String::new();
    }
    class_of(&part.kind).unwrap_or_else(|| part.kind.clone())
}

/// Extra warnings for physical endpoints. Implicit supplies already have
/// targeted errors in the main report, even when loose-pin warnings are off.
#[must_use]
pub fn loose_wire_pins(document: &Document) -> Vec<(Id, String)> {
    loose_findings(document, false)
}

/// All loose pins, including an isolated hidden supply on an unpowered part.
#[must_use]
pub fn loose_pins(document: &Document) -> Vec<String> {
    loose_findings(document, true)
        .into_iter()
        .map(|(_, message)| message)
        .collect()
}

fn loose_findings(document: &Document, include_supplies: bool) -> Vec<(Id, String)> {
    netlist::loose_pins(document)
        .into_iter()
        .filter_map(|(id, pin)| {
            let part = document.parts().iter().find(|p| p.id == id)?;
            if library_symbol::embedded(part)
                .and_then(|body| body.terminal(&pin))
                .is_some_and(|pad| pad.electrical == "no_connect")
            {
                return None;
            }
            let name = if part.label.is_empty() {
                &part.kind
            } else {
                &part.label
            };
            if let Some(rail) = library_symbol::supplies(part)
                .iter()
                .find(|s| s.number == pin)
            {
                return include_supplies.then(|| {
                    (
                        id,
                        format!("{name} pin {pin} has no wired {} supply", rail.name),
                    )
                });
            }
            Some((id, format!("{name} pin {pin} is joined to nothing")))
        })
        .collect()
}

/// What a part is called, falling back on its kind where it has no label.
fn called(document: &Document, id: Id) -> String {
    document
        .parts()
        .iter()
        .find(|part| part.id == id)
        .map_or_default(|part| {
            if part.label.is_empty() {
                part.kind.clone()
            } else {
                part.label.clone()
            }
        })
}

/// Where a finding points, which for the port is the part itself.
fn target_for(id: Id) -> ResultTarget {
    ResultTarget {
        page: PageId(0),
        object: ObjectId(u64::from(id.number())),
        text_identifier: None,
    }
}

#[cfg(test)]
#[path = "rules_check_tests.rs"]
mod rules_check_tests;
