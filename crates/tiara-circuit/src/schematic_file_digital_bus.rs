//! Bind a native bus probe to scalar nets before any simulation runs.
//! `FUN_015264d0` follows the probe tap. `FUN_01526580` looks up the
//! individual wire IDs on the sheet, independently of their geometry.
use std::collections::{BTreeMap, BTreeSet};

use super::{BUS_OUTPUT, Device};
use crate::netlist::{self, Net};
use crate::schematic_document::{Document, Id, Part, Point, WireKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusOutput {
    /// Member IDs and scalar net numbers, least significant first.
    pub members: Vec<(String, u32)>,
}

fn expand(declaration: &str) -> Result<Vec<String>, String> {
    let invalid = || format!("unsupported bus declaration '{declaration}'");
    let (prefix, range) = declaration
        .strip_suffix(']')
        .and_then(|s| s.split_once('['))
        .ok_or_else(invalid)?;
    let (first, last) = range.split_once('-').ok_or_else(invalid)?;
    let index = |s: &str| {
        s.parse::<u32>()
            .ok()
            .filter(|n| n.to_string() == s)
            .ok_or_else(invalid)
    };
    let (first, last) = (index(first)?, index(last)?);
    // FUN_017c4360 expands an inclusive ascending range. One native
    // event has 0x6c bytes, including an eight-byte timestamp.
    if prefix.is_empty()
        || prefix.contains([']', ',', ';'])
        || prefix.contains(char::is_whitespace)
        || last < first
        || last - first >= 100
    {
        return Err(invalid());
    }
    Ok((first..=last).map(|i| format!("{prefix}{i}")).collect())
}

#[derive(Default)]
struct Ids<'a> {
    by_name: BTreeMap<&'a str, BTreeSet<u32>>,
    by_net: BTreeMap<u32, BTreeSet<&'a str>>,
}

impl<'a> Ids<'a> {
    fn insert(&mut self, net: u32, name: &'a str) {
        self.by_name.entry(name).or_default().insert(net);
        self.by_net.entry(net).or_default().insert(name);
    }

    fn output(&self, declaration: &str, tap: u32) -> Result<BusOutput, String> {
        let mut members = Vec::new();
        for name in expand(declaration)? {
            let Some(matches) = self.by_name.get(name.as_str()) else {
                return Err(format!("missing bus member '{name}' of {declaration}"));
            };
            let Some(&net) = matches.first().filter(|_| matches.len() == 1) else {
                return Err(format!("ambiguous bus member '{name}' of {declaration}"));
            };
            if net == tap || self.by_net[&net].len() != 1 {
                return Err(format!(
                    "conflicting assignments for bus member '{name}' on N{net}"
                ));
            }
            members.push((name, net));
        }
        Ok(BusOutput { members })
    }
}

fn probe_net(part: &Part, nets: &[Net]) -> Result<u32, String> {
    if !matches!(&part.native_digital, Some(Ok(device)) if **device == Device::BusOutput) {
        let why = part
            .native_digital
            .as_ref()
            .and_then(|d| d.as_ref().err())
            .copied()
            .unwrap_or("unverified bus output");
        return Err(why.into());
    }
    if !part.has_verified_grid_origin()
        || !matches!(part.pins.as_slice(), [pin] if pin.name == "1" && pin.offset == Point::new(0,0))
    {
        return Err("bus output requires one verified terminal at its origin".into());
    }
    let mut taps = nets
        .iter()
        .filter(|net| !net.is_a_bus && net.pins.iter().any(|(id, _)| *id == part.id));
    let tap = taps.next().ok_or("bus output has no scalar tap")?;
    if taps.next().is_some() || tap.pins.len() != 1 {
        return Err("ambiguous bus output tap shared with another pin".into());
    }
    Ok(tap.number)
}

/// Resolve bus outputs on a sheet using its unmodified local net numbers.
///
/// # Errors
/// Refuses missing or conflicting wire IDs, unverified terminals, and
/// bus trunks which would otherwise be silently dropped from timing.
pub fn bus_outputs(document: &Document, nets: &[Net]) -> Result<BTreeMap<Id, BusOutput>, String> {
    let probes: Vec<_> = document
        .parts()
        .iter()
        .filter(|part| !part.hidden && document.native_component_class(part.id) == Some(BUS_OUTPUT))
        .collect();
    let mut outputs = BTreeMap::new();
    if probes.is_empty() && !nets.iter().any(|net| net.is_a_bus) {
        return Ok(outputs);
    }
    let off_grid = super::super::off_grid_wires(document)
        .map_err(|why| format!("Cannot verify bus wires: {why}"))?;
    let mut points = BTreeMap::new();
    let mut unused = BTreeSet::new();
    for net in nets {
        if net.is_a_bus {
            if !net.pins.is_empty() {
                return Err(format!("N{} is a bus with a direct scalar pin", net.number));
            }
            unused.insert(net.number);
        }
        for &at in &net.places {
            points.insert((net.is_a_bus, at), net.number);
        }
    }
    let mut ids = Ids::default();
    let mut trunks = Vec::new();
    let mut declarations = BTreeMap::<_, BTreeSet<_>>::new();
    for wire in document.wires() {
        let bus = wire.kind == WireKind::Bus;
        let net = *points
            .get(&(bus, wire.from))
            .ok_or("missing wire in bus netlist")?;
        if off_grid.contains(&wire.id.number()) {
            return Err(format!(
                "Cannot verify off-grid wire on N{net} for bus timing"
            ));
        }
        let name = wire.named_identifier().map(|id| id.name.as_str());
        if bus {
            trunks.push((net, wire));
            if let Some(name) = name {
                declarations.entry(net).or_default().insert(name);
            }
        } else if let Some(name) = name {
            ids.insert(net, name);
        }
    }
    // FUN_019a53e0 tests both endpoints against trunk segments. A
    // through crossing or an internal bend alone is not a connection.
    let mut endpoints = BTreeMap::<u32, Vec<Point>>::new();
    for (wire, at) in netlist::scalar_wire_endpoints(document.wires()) {
        let net = points[&(false, wire.from)];
        endpoints.entry(net).or_default().push(at);
    }
    for part in probes {
        let label = if part.label.is_empty() {
            format!("Bus output #{}", part.id.number())
        } else {
            part.label.clone()
        };
        let context = |why: String| format!("{label}: {why}");
        let tap = probe_net(part, nets).map_err(context)?;
        let mut hits = BTreeSet::new();
        for &at in endpoints.get(&tap).into_iter().flatten() {
            for &(number, trunk) in &trunks {
                if netlist::on_segment(at, trunk.from, trunk.to) {
                    hits.insert(number);
                }
            }
        }
        let Some(&trunk) = hits.first() else {
            return Err(context("bus output tap does not end on a bus".into()));
        };
        let names = declarations
            .get(&trunk)
            .ok_or_else(|| context(format!("unnamed bus N{trunk}")))?;
        if hits.len() != 1 || names.len() != 1 {
            return Err(context("ambiguous bus output tap or declaration".into()));
        }
        let declaration = names.first().ok_or("missing bus declaration")?;
        outputs.insert(part.id, ids.output(declaration, tap).map_err(context)?);
        unused.remove(&trunk);
    }
    if let Some(number) = unused.first() {
        return Err(format!(
            "N{number} is a bus without a verified digital bus output"
        ));
    }
    Ok(outputs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        schematic_document::Sheet,
        schematic_file::{self, NativeRecord},
    };

    fn source() -> Vec<u8> {
        std::fs::read(
            std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("digital/bus-output.tsc"),
        )
        .unwrap()
    }

    fn changed(
        mutate: impl FnOnce(&mut Vec<NativeRecord>),
    ) -> Result<BTreeMap<Id, BusOutput>, String> {
        let mut archive = schematic_file::decode_container(&source()).unwrap();
        mutate(&mut archive.records);
        let doc =
            schematic_file::decode(&schematic_file::encode_container(&archive).unwrap()).unwrap();
        bus_outputs(&doc, &netlist::nets(&doc))
    }

    #[test]
    fn native_bus_output_survives_caption_edit_and_checked_save() {
        let original = source();
        let mut sheet = Sheet::holding(schematic_file::decode(&original).unwrap());
        let doc = sheet.document();
        let before = bus_outputs(doc, &netlist::nets(doc)).unwrap();
        assert_eq!(before.len(), 1);
        let (&id, bus) = before.first_key_value().unwrap();
        assert_eq!(
            bus.members
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>(),
            ["Q0", "Q1", "Q2", "Q3"]
        );
        assert_eq!(schematic_file::checked::encode(doc).unwrap().0, original);
        assert!(sheet.set_properties(id, "Word".into(), String::new()));
        let saved = schematic_file::checked::encode(sheet.document()).unwrap().0;
        let reopened = schematic_file::decode(&saved).unwrap();
        assert_eq!(
            bus_outputs(&reopened, &netlist::nets(&reopened)).unwrap(),
            before
        );
        assert_eq!(reopened.parts().last().unwrap().label, "Word");
        let archive = schematic_file::decode_container(&saved).unwrap();
        assert_eq!(archive.records[5].tag, BUS_OUTPUT);
        assert!(archive.records[5].data.ends_with(&[0, 0, 0, 1, 0, 0, 0]));
    }

    #[test]
    fn bus_assignments_require_unambiguous_named_members() {
        let why = changed(|r| r[7].data[29] = b'D').unwrap_err();
        assert!(why.contains("missing bus member 'Q2'"), "{why}");
        let why = changed(|r| r[7].data[30] = b'0').unwrap_err();
        assert!(why.contains("ambiguous bus member 'Q0'"), "{why}");
        let why = changed(|r| {
            let mut other = r[8].clone();
            other.data[29] = b'D';
            r.insert(11, other);
        })
        .unwrap_err();
        assert!(
            why.contains("conflicting assignments for bus member 'Q0'"),
            "{why}"
        );
        for s in [
            "Q[3-0]",
            "Q[0-100]",
            "Q[0-4294967295]",
            "Q[00-01]",
            "[0-3]",
            "Q[2]",
            "Q[0-1],R[2-3]",
        ] {
            assert!(expand(s).is_err(), "{s}");
        }
        assert_eq!(expand("DATA[9-11]").unwrap(), ["DATA9", "DATA10", "DATA11"]);
    }

    fn end_x(wire: &mut NativeRecord, x: i16) {
        for at in [4, 14] {
            wire.data[at..at + 2].copy_from_slice(&x.to_le_bytes());
        }
    }

    #[test]
    fn bus_output_requires_a_real_endpoint_and_verified_display() {
        // A named member need not touch the trunk. The probe tap must.
        assert!(changed(|r| end_x(&mut r[7], 20 * 8)).is_ok());
        let why = changed(|r| end_x(&mut r[11], 20 * 8)).unwrap_err();
        assert!(why.contains("does not end on a bus"), "{why}");
        let why = changed(|r| end_x(&mut r[11], 30 * 8 + 1)).unwrap_err();
        assert!(why.contains("off-grid"), "{why}");
        let why = changed(|r| {
            let mut other = r[6].clone();
            for at in [0, 10] {
                other.data[at..at + 2].copy_from_slice(&(40_i16 * 8).to_le_bytes());
            }
            end_x(&mut other, 40 * 8);
            r.insert(11, other);
        })
        .unwrap_err();
        assert!(why.contains("ambiguous bus output tap"), "{why}");
        for at in [109, 110, 111, 112, 114, 115] {
            let why = changed(|r| r[5].data[at] ^= 1).unwrap_err();
            assert!(why.contains("unsupported bus output"), "{why}");
        }
        assert!(changed(|r| r[5].version = 0x44).is_err());
    }
}
