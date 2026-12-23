use super::{Asset, Item, configured_placement};
use std::path::Path;
use tiara_circuit::{library_symbol, netlist, schematic_document::Point};
use tiara_parts::drawing::Drawing;

// For units with one independent terminal per visible pad. A wire probe on
// every pin detects both lost pads and unintended connections after reload.
pub(super) fn verify_wired_styles(item: &Item, unit: u16, saved: &Path) -> Result<Drawing, String> {
    let name = item.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(name.to_owned());
    };
    assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{name}");
    let (standard, _) = probe_unit(item, unit, 1, &[], saved)?;
    let (alternative, drawing) = probe_unit(item, unit, 2, &[], saved)?;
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
    let name = item.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(name.to_owned());
    };
    let mut source: Vec<_> = symbol
        .pins
        .iter()
        .filter(|pin| pin.unit == 0 || pin.unit == unit)
        .filter(|pin| pin.style == 0 || pin.style == style)
        .filter(|pin| !(pin.hidden && pin.electrical == "no_connect"))
        .cloned()
        .collect();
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
        editor.edit(crate::Edit::Wire { from, to })?;
        probes.push((number.to_owned(), to));
    }
    editor.save(saved)?;
    let doc = tiara_core::macro_file::read(saved)
        .map_err(|why| why.to_string())?
        .circuit;
    let body = library_symbol::embedded(&doc.parts()[0]).ok_or("lost drawing")?;
    assert_eq!(body.style, style);
    assert_eq!(body.pins, source, "{name}");
    for (pad, at) in &probes {
        let net = netlist::net_at(&doc, *at).ok_or("missing net")?;
        assert_eq!(net.pins.len(), 1, "{name} pad {pad}");
        assert_eq!(&net.pins[0].1, pad, "{name}");
    }
    Ok((probes, body.clone()))
}
