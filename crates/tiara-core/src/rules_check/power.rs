//! `KiCad` distinguishes power input from power output. Keep that distinction
//! here without changing the nine entries in the native compatibility matrix.
use std::collections::{BTreeMap, BTreeSet};

use super::{Document, Id, Part, called, ground_part, library_symbol, netlist, target_for};
use crate::electrical_rules::{Finding, FindingSeverity};
use tiara_circuit::stock_components::kind_for_native_tag;

// Both leads of a voltage source can supply a rail (including negative supplies).
// A loose return, shorted source or a catalogue part called "V" is insufficient.
fn voltage_source(document: &Document, part: &Part) -> bool {
    if part.catalogue.is_some() || part.pins.len() != 2 || document.macro_body(part.id).is_some() {
        return false;
    }
    if let Some(tag) = document.native_component_class(part.id) {
        return matches!(kind_for_native_tag(tag), Some("VS" | "VG"));
    }
    if let Some(r) = &part.registry {
        return matches!(
            (r.code, r.id.as_str()),
            (14, "id_component_voltage_source") | (16, "id_component_voltage_generator")
        );
    }
    matches!(part.kind.as_str(), "V" | "VS" | "VG")
}

fn driven_nets(
    document: &Document,
    nets: &[netlist::Net],
    class_of: &impl Fn(&str) -> Option<String>,
) -> BTreeSet<u32> {
    let ports = document.macro_ports();
    let mut sources = BTreeMap::<Id, BTreeSet<u32>>::new();
    let mut references = BTreeSet::new();
    for part in document.parts().iter().filter(|p| !p.hidden) {
        if ground_part(document, part, class_of) || ports.iter().any(|(id, _)| *id == part.id) {
            references.insert(part.id);
        } else if voltage_source(document, part) {
            sources.insert(part.id, BTreeSet::new());
        }
    }
    let mut driven = BTreeSet::new();
    for net in nets.iter().filter(|n| !n.is_a_bus) {
        for id in &net.parts {
            if references.contains(id) {
                driven.insert(net.number);
            }
            if let Some(ends) = sources.get_mut(id) {
                ends.insert(net.number);
            }
        }
    }
    for ends in sources.into_values().filter(|ends| ends.len() == 2) {
        driven.extend(ends);
    }
    driven
}

#[derive(Default)]
struct Rail<'a> {
    names: BTreeSet<&'a str>,
    inputs: Vec<(Id, &'a str)>,
    outputs: Vec<(Id, &'a str)>,
    // Multiple bonded pads of a single named output form one driver.
    drivers: BTreeSet<(Id, &'a str)>,
    flagged: bool,
}

impl<'a> Rail<'a> {
    fn pin(&mut self, part: &'a Part, number: &str) {
        let Some(body) = library_symbol::embedded(part) else {
            return;
        };
        let Some(pin) = body.terminal(number) else {
            return;
        };
        match pin.electrical.as_str() {
            "power_in" => {
                if let Some((_, name)) = library_symbol::power_label(part) {
                    self.names.insert(name);
                } else if pin.hidden {
                    self.names.insert(&pin.name);
                }
                self.inputs.push((part.id, &pin.number));
            }
            "power_out" if body.power.is_some() => self.flagged = true,
            "power_out" => {
                let key = if matches!(pin.name.as_str(), "" | "~") {
                    &pin.number
                } else {
                    &pin.name
                };
                self.drivers.insert((part.id, key));
                self.outputs.push((part.id, &pin.number));
            }
            _ => {}
        }
    }

    fn finding(&self, document: &Document, net: &netlist::Net, driven: bool) -> Option<Finding> {
        let (reason, pins) = if self.drivers.len() > 1 {
            ("has conflicting power outputs", &self.outputs)
        } else if !driven && !self.flagged && self.outputs.is_empty() && !self.inputs.is_empty() {
            ("has no power driver", &self.inputs)
        } else {
            return None;
        };
        let name = if self.names.is_empty() {
            net.name()
        } else {
            self.names.iter().copied().collect::<Vec<_>>().join(" / ")
        };
        let mut ids = BTreeSet::new();
        let pads = pins
            .iter()
            .map(|(id, pad)| {
                ids.insert(*id);
                format!("{} pad {pad}", called(document, *id))
            })
            .collect::<Vec<_>>()
            .join(", ");
        Some((
            FindingSeverity::Error,
            format!("{name} {reason} ({pads})"),
            ids.into_iter().map(target_for).collect(),
        ))
    }
}

pub(super) fn findings(
    document: &Document,
    nets: &[netlist::Net],
    class_of: &impl Fn(&str) -> Option<String>,
) -> Vec<Finding> {
    let parts: BTreeMap<_, _> = document
        .parts()
        .iter()
        .filter(|p| !p.hidden && library_symbol::embedded(p).is_some())
        .map(|p| (p.id, p))
        .collect();
    if parts.is_empty() {
        return Vec::new();
    }
    let mut result = netlist::missing_supplies(document, nets)
        .into_iter()
        .map(|(part, pin)| {
            (
                FindingSeverity::Error,
                format!(
                    "{} pad {} has no wired {} supply",
                    called(document, part.id),
                    pin.number,
                    pin.name
                ),
                vec![target_for(part.id)],
            )
        })
        .collect::<Vec<_>>();
    let driven = driven_nets(document, nets, class_of);
    // Isolated hidden pads already have missing-wire findings.
    for net in nets
        .iter()
        .filter(|net| !net.is_a_bus && !net.places.is_empty())
    {
        let mut rail = Rail::default();
        for (id, number) in &net.pins {
            if let Some(part) = parts.get(id) {
                rail.pin(part, number);
            }
        }
        if let Some(issue) = rail.finding(document, net, driven.contains(&net.number)) {
            result.push(issue);
        }
    }
    result
}
