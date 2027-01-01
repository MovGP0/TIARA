use super::{Asset, Item, configured_placement};
use std::path::Path;
use tiara_circuit::{library_symbol, netlist, schematic_document::Point};
use tiara_parts::drawing::Drawing;

// A wire probe on every pin detects lost pads and unintended connections.
pub(super) fn verify_wired_styles(item: &Item, unit: u16, saved: &Path) -> Result<Drawing, String> {
    verify_bonded_styles(item, unit, saved, default_bonds(item))
}

pub(super) fn verify_bonded_styles(
    item: &Item,
    unit: u16,
    saved: &Path,
    groups: &[&[&str]],
) -> Result<Drawing, String> {
    let name = item.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(name.to_owned());
    };
    assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{name}");
    let (standard, _) = probe_groups(item, unit, 1, &[], saved, groups)?;
    let (alternative, drawing) = probe_groups(item, unit, 2, &[], saved, groups)?;
    assert_eq!(standard, alternative, "{name} unit {unit}");
    Ok(drawing)
}

type Probes = Vec<(String, Point)>;

pub(super) fn probe_unit(
    item: &Item,
    unit: u16,
    style: u16,
    functions: &[(String, u16)],
    saved: &Path,
) -> Result<(Probes, Drawing), String> {
    probe_groups(item, unit, style, functions, saved, default_bonds(item))
}

fn default_bonds(item: &Item) -> &'static [&'static [&'static str]] {
    match item.name.as_str() {
        "LED_AVAGO_ASMT-MYB9" => &[&["1", "3"]],
        _ => &[],
    }
}

// Groups are supplied by the fixture independently of the imported netlist.
pub(super) fn probe_groups(
    item: &Item,
    unit: u16,
    style: u16,
    functions: &[(String, u16)],
    saved: &Path,
    groups: &[&[&str]],
) -> Result<(Probes, Drawing), String> {
    let name = item.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(name.to_owned());
    };
    // Implicit supply nets have no endpoints. Hidden stack members still do.
    let (supplies, mut source): (Vec<_>, Vec<_>) = symbol
        .pins
        .iter()
        .filter(|pin| pin.unit == 0 || pin.unit == unit)
        .filter(|pin| pin.style == 0 || pin.style == style)
        .filter(|pin| !(pin.hidden && pin.electrical == "no_connect"))
        .cloned()
        .partition(|pin| pin.hidden && pin.electrical == "power_in");
    for (number, function) in functions {
        tiara_parts::select_function(&mut source, number, *function)?;
    }
    let mut editor = crate::Editor::default();
    let entry = configured_placement(item, unit, style, functions)?;
    let state = editor.place_model(&entry, Point::new(50, 50))?;
    let part = &state.parts[0];
    let endpoints = part.pin_places();
    assert_eq!(endpoints.len(), source.len(), "{name}");
    let mut probes = Vec::new();
    let mut wires = Vec::new();
    for (number, from) in endpoints {
        let pin = source
            .iter()
            .find(|p| p.number == number)
            .ok_or("lost pin")?;
        let (dx, dy) = match pin.angle {
            0 => (-1, 0),
            180 => (1, 0),
            90 => (0, 1),
            270 => (0, -1),
            _ => return Err(format!("invalid pin angle on {name}")),
        };
        let to = Point::new(from.x + dx, from.y + dy);
        // A stack has multiple package pads at one schematic endpoint.
        if !probes.iter().any(|(_, point)| *point == to) {
            wires.push((from, to));
        }
        probes.push((number.to_owned(), to));
    }
    if !wires.is_empty() {
        editor.wire_test_terminals(&wires)?;
    }
    editor.save(saved)?;
    let doc = tiara_core::macro_file::read(saved)
        .map_err(|why| why.to_string())?
        .circuit;
    let body = library_symbol::embedded(&doc.parts()[0]).ok_or("lost drawing")?;
    assert_eq!(body.style, style);
    assert_eq!(body.pins, source, "{name}");
    assert_eq!(body.supplies, supplies, "{name}");
    let nets = netlist::nets(&doc);
    for (pad, at) in &probes {
        let net = nets
            .iter()
            .find(|net| net.holds(*at))
            .ok_or("missing net")?;
        let single = [pad.as_str()];
        let expected = groups
            .iter()
            .copied()
            .find(|pads| pads.contains(&pad.as_str()))
            .unwrap_or(&single);
        let mut actual: Vec<_> = net.pins.iter().map(|(_, n)| n.as_str()).collect();
        actual.sort_unstable();
        assert_eq!(actual, expected, "{name} pad {pad}");
    }
    Ok((probes, body.clone()))
}
