//! Isolated converters with a floating secondary and an optional remote pin.

use super::enabled_ldo::{Pin, import};
use super::wiring::probe_groups;
use super::{Asset, Item, verify_wired_styles};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Geometry};

/// Grid column and row for the pad, chosen by its expected pin name.
fn slot(pins: &[Pin], number: &str, name: &str) -> Result<(i32, i32), String> {
    match pins.iter().find(|pin| pin.0 == number).map(|pin| pin.1) {
        Some("+Vin") => Ok((-4, 1)),
        Some("-Vin") => Ok((-4, -1)),
        Some("OnOff" | "Remote") => Ok((-4, 0)),
        Some("+Vout") => Ok((4, 1)),
        Some("-Vout") => Ok((4, -1)),
        Some("0V" | "Common" | "Com") => Ok((4, 0)),
        Some(other) => Err(format!("{name} unexpected pin {other} on pad {number}")),
        None => Err(format!("{name} unexpected pad {number}")),
    }
}

// Both named body styles probed with pad groups supplied by the fixture.
fn verify_grouped_styles(item: &Item, saved: &Path, groups: &[&[&str]]) -> Result<Drawing, String> {
    let name = item.name.as_str();
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(name.to_owned());
    };
    assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{name}");
    let (standard, _) = probe_groups(item, 1, 1, &[], saved, groups)?;
    let (alternative, drawing) = probe_groups(item, 1, 2, &[], saved, groups)?;
    assert_eq!(standard, alternative, "{name} unit 1");
    Ok(drawing)
}

pub(super) fn check_isolated(item: &Item, pins: &[Pin], saved: &Path) -> Result<(), String> {
    check_grouped(item, pins, saved, &[])
}

pub(super) fn check_grouped(
    item: &Item,
    pins: &[Pin],
    saved: &Path,
    groups: &[&[&str]],
) -> Result<(), String> {
    import(item, pins)?;
    let drawing = if groups.is_empty() {
        verify_wired_styles(item, 1, saved)?
    } else {
        verify_grouped_styles(item, saved, groups)?
    };
    check_drawing(item, pins, &drawing)
}

fn check_drawing(item: &Item, pins: &[Pin], drawing: &Drawing) -> Result<(), String> {
    let name = &item.name;
    let mut connected: Vec<_> = pins
        .iter()
        .filter(|pin| pin.2 != "no_connect")
        .map(|pin| pin.0)
        .collect();
    connected.sort_unstable();
    let mut drawn: Vec<_> = drawing.pins.iter().map(|pin| pin.number.as_str()).collect();
    drawn.sort_unstable();
    assert_eq!(drawn, connected, "{name}");
    let pitch = 2_540_000;
    for pin in &drawing.pins {
        let (col, row) = slot(pins, pin.number.as_str(), name)?;
        assert_eq!(
            pin.position_nm,
            [col * pitch, row * pitch],
            "{name} pad {}",
            pin.number
        );
        assert_eq!(pin.angle, if col < 0 { 0 } else { 180 }, "{name}");
        assert_eq!(pin.length_nm, pitch, "{name}");
    }

    // IEC 60617 example 13-11-04. Two identical open U shapes, separated
    // by two parallel, rising isolation strokes. Coordinates are in nm.
    let u = |x| {
        [
            [x, 4_550_000],
            [x, 3_750_000],
            [x + 250_000, 3_500_000],
            [x + 750_000, 3_500_000],
            [x + 1_000_000, 3_750_000],
            [x + 1_000_000, 4_550_000],
        ]
    };
    let slash = |x| [[x, 3_550_000], [x + 500_000, 4_500_000]];
    let mut strokes: Vec<_> = drawing
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Polyline { points } => Some(points.as_slice()),
            _ => None,
        })
        .collect();
    strokes.sort_unstable();
    assert_eq!(
        strokes,
        [
            &u(-1_950_000)[..],
            &slash(-550_000),
            &slash(50_000),
            &u(950_000)
        ],
        "{name}"
    );
    Ok(())
}
