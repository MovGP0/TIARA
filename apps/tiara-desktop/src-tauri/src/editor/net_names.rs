use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use tiara_circuit::schematic_document::{Document, Id, Point, WireKind};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetName {
    pub at: Point,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wire: Option<Id>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub visible: bool,
}

/// Saved labels follow their wires. Otherwise prefer the rail name over a generated number.
pub(super) fn of_document(document: &Document) -> Vec<NetName> {
    let rails: BTreeMap<_, _> = document
        .parts()
        .iter()
        .filter(|part| !part.hidden && document.is_power_marker(part))
        .filter_map(|part| Some((part.id, tiara_circuit::library_symbol::power_label(part)?.1)))
        .collect();
    let mut groups = BTreeSet::new();
    let mut names: Vec<_> = document
        .wires()
        .iter()
        .filter_map(|wire| {
            let id = wire.named_identifier()?;
            groups.insert(id.group).then(|| NetName {
                at: Point::new(
                    i32::midpoint(wire.from.x, wire.to.x),
                    i32::midpoint(wire.from.y, wire.to.y),
                ),
                name: id.name.clone(),
                wire: Some(wire.id),
                visible: id.visible,
            })
        })
        .collect();
    let named_points = document
        .wires()
        .iter()
        .filter(|wire| wire.named_identifier().is_some())
        .flat_map(|wire| [wire.from, wire.to].map(|at| (at, wire.kind == WireKind::Bus)))
        .collect::<BTreeSet<_>>();
    names.extend(
        tiara_circuit::netlist::connected_wires(document)
            .into_iter()
            .filter(|net| {
                !net.places
                    .iter()
                    .any(|at| named_points.contains(&(*at, net.is_a_bus)))
            })
            .filter_map(|net| {
                net.places.first().map(|at| NetName {
                    at: *at,
                    name: net
                        .parts
                        .iter()
                        .filter_map(|id| rails.get(id))
                        .min()
                        .map_or_else(|| net.name(), |name| (*name).to_owned()),
                    wire: None,
                    visible: false,
                })
            }),
    );
    names
}

pub(super) fn wire_selection(document: &Document, id: u32) -> Result<Vec<Id>, String> {
    let wire = document
        .wires()
        .iter()
        .find(|wire| wire.id.number() == id)
        .ok_or("Select a wire segment.")?;
    let net = tiara_circuit::netlist::connected_wires(document)
        .into_iter()
        .find(|net| net.is_a_bus == (wire.kind == WireKind::Bus) && net.holds(wire.from))
        .ok_or("The wire is no longer connected.")?;
    // A bus carries multiple independent members. Do not select all of
    // their branches as though they belonged to one scalar signal.
    if net.is_a_bus {
        return Ok(vec![wire.id]);
    }
    let points: BTreeSet<_> = net.places.into_iter().collect();
    Ok(document
        .wires()
        .iter()
        .filter(|segment| segment.kind == WireKind::Wire && points.contains(&segment.from))
        .map(|segment| segment.id)
        .collect())
}

#[test]
fn bus_tap_selection_keeps_scalar_and_group_separate() -> Result<(), String> {
    use tiara_circuit::schematic_document::Sheet;
    for order in [
        [WireKind::Bus, WireKind::Wire],
        [WireKind::Wire, WireKind::Bus],
    ] {
        let mut sheet = Sheet::default();
        let tap = Point::new(0, 0);
        for kind in order {
            let to = if kind == WireKind::Bus {
                Point::new(0, 5)
            } else {
                Point::new(5, 0)
            };
            sheet.draw_wire(tap, to, kind);
        }
        let doc = sheet.document();
        assert_eq!(of_document(doc).len(), 2);
        for wire in doc.wires() {
            assert_eq!(wire_selection(doc, wire.id.number())?, [wire.id]);
        }
    }
    Ok(())
}
