//! Isolated converters with a floating secondary and an optional remote pin.

use super::enabled_ldo::{Pin, import};
use super::wiring::probe_groups;
use super::{Asset, Item};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Geometry};

const PITCH: i32 = 2_540_000;

/// Connection columns and top pin row in 100 mil grid steps.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub left: i32,
    pub right: i32,
    pub top: i32,
}

fn slot(frame: Frame, pins: &[Pin], number: &str, name: &str) -> Result<(i32, i32), String> {
    // The ADuM6000 uses sequential SOIC numbering, including four visible NCs.
    if name == "ADuM6000" {
        return match number.parse::<i32>() {
            Ok(pad @ 1..=8) => Ok((frame.left, 4 - pad)),
            Ok(pad @ 9..=16) => Ok((frame.right, pad - 13)),
            _ => Err(format!("{name} unexpected pad {number}")),
        };
    }
    match pins.iter().find(|pin| pin.0 == number).map(|pin| pin.1) {
        Some("+Vin" | "+VIN" | "VIN+" | "+IN") => Ok((frame.left, frame.top)),
        Some("-Vin" | "-VIN" | "VIN-" | "-IN") => Ok((frame.left, -frame.top)),
        Some("BUS") => Ok((frame.left, 1)),
        Some("Remote") if frame.top == 2 && pins.iter().any(|pin| pin.1 == "BUS") => {
            Ok((frame.left, -1))
        }
        Some(
            "OnOff" | "Remote" | "Remote_on/off" | "ON/~{OFF}" | "~{ON}/OFF" | "On/~{Off}"
            | "Control" | "~{Dis}/Sync" | "ON/OFF",
        ) => Ok((frame.left, 0)),

        // MGJ3 prints a table of mode-dependent voltages beside four unnamed outputs.
        Some("") if name.starts_with("MGJ3") => match number {
            "10" => Ok((frame.right, 3)),
            "9" => Ok((frame.right, 1)),
            "8" => Ok((frame.right, -1)),
            "7" => Ok((frame.right, -3)),
            _ => Err(format!("{name} unexpected output on pad {number}")),
        },
        Some("Pulse_Out") => Ok((frame.left, 2)),
        Some("UVLO") => Ok((frame.left, -2)),
        Some("Case") => Ok((frame.left, -3)),
        Some("+Sense") => Ok((frame.right, 3)),
        Some("-Sense") => Ok((frame.right, -3)),
        Some("+Vout" | "+VOUT" | "VOUT+" | "+OUT" | "+VDC") => Ok((frame.right, frame.top)),
        // On the single-output ISU02, pad 9 is the centre return and pad 7 is NC.
        Some("-VOUT") if number == "9" && name.starts_with("ISU02") => Ok((frame.right, 0)),
        // The single-output ATA uses the centre lead for its output return.
        Some("-VOUT")
            if number == "10"
                && name.starts_with("ATA00")
                && pins.iter().any(|pin| pin.0 == "8" && pin.2 == "no_connect") =>
        {
            Ok((frame.right, 0))
        }
        Some("-Vout" | "-VOUT" | "VOUT-" | "-OUT" | "-VDC") => Ok((frame.right, -frame.top)),
        Some("0V" | "Common" | "Com" | "COMMON" | "COM" | "CM" | "ADJ" | "Trim" | "TRIM") => {
            Ok((frame.right, 0))
        }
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
    check_layout(
        item,
        pins,
        saved,
        groups,
        Frame {
            left: -4,
            right: 4,
            top: 1,
        },
    )
}

pub(super) fn check_layout(
    item: &Item,
    pins: &[Pin],
    saved: &Path,
    groups: &[&[&str]],
    frame: Frame,
) -> Result<(), String> {
    import(item, pins)?;
    let drawing = verify_grouped_styles(item, saved, groups)?;
    let name = &item.name;
    let mut connected: Vec<_> = pins
        .iter()
        .filter(|pin| !pin.3 || pin.2 != "no_connect")
        .map(|pin| pin.0)
        .collect();
    connected.sort_unstable();
    let mut drawn: Vec<_> = drawing.pins.iter().map(|pin| pin.number.as_str()).collect();
    drawn.sort_unstable();
    assert_eq!(drawn, connected, "{name}");
    for pin in &drawing.pins {
        let (col, row) = slot(frame, pins, pin.number.as_str(), name)?;
        assert_eq!(
            pin.position_nm,
            [col * PITCH, row * PITCH],
            "{name} pad {}",
            pin.number
        );
        assert_eq!(pin.angle, if col < 0 { 0 } else { 180 }, "{name}");
        assert_eq!(pin.length_nm, PITCH, "{name}");
    }

    check_marker(name, &drawing, frame);
    Ok(())
}

fn check_marker(name: &str, drawing: &Drawing, frame: Frame) {
    // Leave room for the configuration table on the right of MGJ3.
    let offset = if name.starts_with("MGJ3") {
        PITCH / 2
    } else {
        0
    };
    // The asymmetric TMR 1SM body is centred between the two pin columns.
    let dx = (frame.left + frame.right) * (PITCH / 2) - offset;
    // The ADuM6000 body extends half a grid step higher than the module frames.
    let dy = (frame.top - 1) * PITCH + if name == "ADuM6000" { PITCH / 2 } else { 0 };
    // IEC 60617 example 13-11-04. Two identical open U shapes, separated
    // by two parallel, rising isolation strokes. Coordinates are in nm.
    let u = |x| {
        [
            [x, dy + 4_550_000],
            [x, dy + 3_750_000],
            [x + 250_000, dy + 3_500_000],
            [x + 750_000, dy + 3_500_000],
            [x + 1_000_000, dy + 3_750_000],
            [x + 1_000_000, dy + 4_550_000],
        ]
    };
    let slash = |x| [[x, dy + 3_550_000], [x + 500_000, dy + 4_500_000]];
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
            &u(dx - 1_950_000)[..],
            &slash(dx - 550_000),
            &slash(dx + 50_000),
            &u(dx + 950_000)
        ],
        "{name}"
    );
}
