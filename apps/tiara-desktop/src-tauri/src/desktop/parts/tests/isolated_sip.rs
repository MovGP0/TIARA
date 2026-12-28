//! Isolated SIP-8 converters with a floating secondary and an optional remote pin.

use super::enabled_ldo::{Pin, import};
use super::{Item, verify_wired_styles};
use std::path::Path;
use tiara_parts::drawing::Geometry;

pub(super) fn check_sip(item: &Item, pins: &[Pin], saved: &Path) -> Result<(), String> {
    import(item, pins)?;
    let name = &item.name;
    let drawing = verify_wired_styles(item, 1, saved)?;
    let mut visible: Vec<_> = pins.iter().filter(|pin| !pin.3).map(|pin| pin.0).collect();
    visible.sort_unstable();
    let mut drawn: Vec<_> = drawing.pins.iter().map(|pin| pin.number.as_str()).collect();
    drawn.sort_unstable();
    assert_eq!(drawn, visible, "{name}");
    let dual = visible.contains(&"8");
    let pitch = 2_540_000;
    for pin in &drawing.pins {
        let (col, row) = match pin.number.as_str() {
            "1" => (-4, -1),
            "2" => (-4, 1),
            "3" => (-4, 0),
            "6" => (4, 1),
            "7" if dual => (4, 0),
            "7" | "8" => (4, -1),
            n => return Err(format!("{name} unexpected pad {n}")),
        };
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
