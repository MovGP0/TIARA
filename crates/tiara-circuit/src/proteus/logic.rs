//! Only isolated, fully identified two-input logic experiments. No implicit
//! supplies, pin order assumptions, or feedback from a probe's stored state.
use super::{Contact, Network};
use crate::logic_gate::Logic;
use std::collections::{BTreeMap, BTreeSet};
use tiara_format_pdsprj::{Component, Schematic};

/// Indices identify source devices and nets in the inspection report.
#[derive(Debug, PartialEq, Eq)]
pub struct GatePreview {
    pub device: usize,
    /// D0, D1 and Q, in that order.
    pub nets: [usize; 3],
    pub inputs: [bool; 2],
    pub probe: bool,
    /// Q for input pairs 00, 01, 10 and 11.
    pub table: [bool; 4],
}

pub(super) fn logic(part: &Component) -> Option<Logic> {
    let fields = part.digital_primitive()?;
    if fields.state.is_some() || part.value.text != part.device || part.pins.len() != 3 {
        return None;
    }
    match (part.device.as_str(), fields.name) {
        ("AND", "AND_2") => Some(Logic::And),
        ("OR", "OR_2") => Some(Logic::Or),
        ("XOR", "XOR_2") => Some(Logic::Xor),
        _ => None,
    }
}

pub(super) fn endpoint(part: &Component, device: &str) -> Option<bool> {
    let (primitive, name) = match device {
        "LOGICPROBE" => ("RTDPROBE", "D0"),
        "LOGICTOGGLE" | "LOGICSTATE" => ("RTDSTATE", "Q0"),
        _ => return None,
    };
    let [pin] = part.pins.as_slice() else {
        return None;
    };
    let fields = part.digital_primitive()?;
    if part.device != device
        || fields.name != primitive
        || pin.name.as_deref() != Some(name)
        || !part.value.text.is_empty()
    {
        return None;
    }
    fields.state
}

pub(super) fn preview(
    source: &Schematic,
    rows: &[Network<'_>],
    membership: &BTreeMap<Contact, usize>,
) -> Option<Vec<GatePreview>> {
    if !source.generators.is_empty()
        || !source.terminals.is_empty()
        || source.components.is_empty()
        || source.components.len() > 64
        || rows.len() * 4 != source.components.len() * 3
    {
        return None;
    }
    let parts: BTreeMap<_, _> = source.components.iter().map(|p| (p.offset, p)).collect();
    let mut used = BTreeSet::new();
    let mut result = Vec::new();
    for (device, gate) in source.components.iter().enumerate() {
        let Some(op) = logic(gate) else { continue };
        if !used.insert(gate.offset) {
            return None;
        }
        let mut read = |name| {
            let i = gate
                .pins
                .iter()
                .position(|pin| pin.name.as_deref() == Some(name))?;
            let key = (gate.offset, i);
            let row = *membership.get(&key)?;
            let [a, b] = rows.get(row)?.contacts.as_slice() else {
                return None;
            };
            let other = if *a == key { b } else { a };
            if !used.insert(other.0) {
                return None;
            }
            let part = parts.get(&other.0)?;
            let expected = if name == "Q" {
                "LOGICPROBE"
            } else {
                "LOGICSTATE"
            };
            Some((row, endpoint(part, expected)?))
        };
        let (a, d0) = read("D0")?;
        let (b, d1) = read("D1")?;
        let (q, probe) = read("Q")?;
        result.push(GatePreview {
            device,
            nets: [a, b, q],
            inputs: [d0, d1],
            probe,
            table: [[false, false], [false, true], [true, false], [true, true]]
                .map(|inputs| op.of(&inputs)),
        });
    }
    (used.len() == source.components.len()).then_some(result)
}
