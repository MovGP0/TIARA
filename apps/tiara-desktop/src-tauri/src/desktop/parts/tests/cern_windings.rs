use super::cern::{check, find};
use super::wiring::probe_groups;
use super::{Asset, Item};
use std::path::Path;
use tiara_parts::drawing::{Drawing, Fill, Geometry};

const GRID: i32 = 1_270_000;

// Each tuple identifies a physical pad, its function and coordinates in 50 mil steps.
// Windings and application-side jumpers must never merge distinct package nets.
pub(super) type Site<'a> = (&'a str, &'a str, i32, i32);
pub(super) fn winding(
    items: &[Item],
    file: &Path,
    name: &str,
    sites: &[Site<'_>],
) -> Result<(Drawing, Drawing), String> {
    winding_unit(items, file, name, 1, sites)
}

pub(super) fn winding_unit(
    items: &[Item],
    file: &Path,
    name: &str,
    unit: u16,
    sites: &[Site<'_>],
) -> Result<(Drawing, Drawing), String> {
    let item = find(items, name)?;
    let Asset::Symbol(symbol) = &item.asset else {
        return Err(name.to_owned());
    };
    assert!(symbol.bonds.is_empty() && symbol.package_bonds.is_empty());
    assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"]);
    let (a, standard) = probe_groups(item, unit, 1, &[], file, &[])?;
    let (b, iec) = probe_groups(item, unit, 2, &[], file, &[])?;
    assert_eq!(a, b, "{name}");
    assert_eq!(standard.pins, iec.pins, "{name}");
    assert_eq!(iec.pins.len(), sites.len(), "{name}");
    for &(number, label, x, y) in sites {
        let role = if matches!(label, "NC" | "NU" | "DNC" | "NP") {
            "no_connect"
        } else {
            "passive"
        };
        check(&iec, number, label, role)?;
        let pin = iec.terminal(number).ok_or("missing winding terminal")?;
        assert_eq!(pin.position_nm, [x * GRID, y * GRID], "{name} {number}");
        assert_eq!(pin.angle, if x <= 0 { 0 } else { 180 });
        assert_eq!(pin.shape, "line");
        assert!(!pin.hidden);
    }
    Ok((standard, iec))
}

// Centres in micrometres. Junctions also use filled circles, so counting
// circles alone cannot verify which end carries the polarity mark.
pub(super) fn marks(body: &Drawing, points: &[[i32; 2]]) {
    for &[x, y] in points {
        assert!(
            body.artwork.graphics.iter().any(|g| g.fill == Fill::Outline
                && matches!(g.geometry,Geometry::Circle{center,..} if center==[x*1000,y*1000])),
            "missing mark at ({x}, {y})"
        );
    }
}
