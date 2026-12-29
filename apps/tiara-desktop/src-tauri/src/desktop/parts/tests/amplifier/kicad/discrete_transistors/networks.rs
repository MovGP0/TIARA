use tiara_parts::{Component, drawing::Geometry};

use super::super::{Asset, Path, files};
use super::{IEC_STYLE, check_bipolar, iec_lines, open_arrow, pin};

const MIRROR: &[&str] = &["C2/B1/B2", "C1", "E1", "E2"];
const BEC: &[&str] = &["B", "E", "C"];
const ECB: &[&str] = &["E", "C", "B"];

/// Name, pad roles in pad order, and polarity (1 for NPN, -1 for PNP).
const PARTS: [(&str, &[&str], i32); 8] = [
    ("BCV61", MIRROR, 1),
    ("BCV62", MIRROR, -1),
    ("Q_Dual_NPN_C2C1E1E2", MIRROR, 1),
    ("Q_Dual_PNP_C2C1E1E2", MIRROR, -1),
    ("Q_NPN_BRT_BEC", BEC, 1),
    ("Q_NPN_BRT_ECB", ECB, 1),
    ("Q_PNP_BRT_BEC", BEC, -1),
    ("Q_PNP_BRT_ECB", ECB, -1),
];

#[test]
fn current_mirrors_and_bias_networks_keep_pad_roles_and_polarity() -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/Transistor_BJT.kicad_sym");
    let items = files::load(&path, None)?;
    for (name, roles, polarity) in PARTS {
        let component = items
            .iter()
            .find_map(|item| match &item.asset {
                Asset::Symbol(component) if item.name == name => Some(component),
                _ => None,
            })
            .ok_or_else(|| format!("{name} is missing"))?;
        assert_eq!(component.body_styles, ["Standard", "IEC 60617"], "{name}");
        assert_eq!(component.pins.len(), roles.len(), "{name} pad count");
        for (index, role) in roles.iter().enumerate() {
            let pad = pin(component, name, role);
            assert_eq!(pad.number, (index + 1).to_string(), "{name} {role}");
            assert_eq!((pad.unit, pad.style), (1, 0), "{name} {role} is shared");
            let kind = if *role == "B" { "input" } else { "passive" };
            assert_eq!(pad.electrical, kind, "{name} {role}");
        }
        if roles == MIRROR {
            check_mirror(component, name, polarity);
        } else {
            check_bipolar(component, name, polarity);
            check_resistors(component, name);
        }
    }
    Ok(())
}

fn check_mirror(component: &Component, name: &str, polarity: i32) {
    if name.starts_with("BCV") {
        assert_eq!(component.field("Footprint"), "Package_TO_SOT_SMD:SOT-143");
        // A trailing wildcard would also allow the reverse-pinned SOT-143R.
        assert_eq!(component.field("ki_fp_filters"), "SOT?143");
    }
    let lines = iec_lines(component);
    for role in ["E1", "E2"] {
        let [x, y] = pin(component, name, role).position_nm;
        let half: Vec<_> = lines
            .iter()
            .copied()
            .filter(|line| line.iter().all(|p| p[0].signum() == x.signum()))
            .collect();
        let (tip, direction) = open_arrow(&half, name);
        assert_eq!(tip[1].signum(), y.signum(), "{name} {role}");
        assert_eq!(
            direction,
            [polarity * x.signum(), polarity * y.signum()],
            "{name} {role}"
        );
    }
    // The common base line feeds back to the inner end of pad 1.
    let reference = pin(component, name, MIRROR[0]);
    let [x, y] = reference.position_nm;
    let end = [x, y - y.signum() * reference.length_nm];
    assert!(
        lines.iter().any(|line| matches!(*line, [[0,0],corner,last]
        if *last==end && *corner==[0,end[1]])),
        "{name} reference connection"
    );
    assert!(
        lines.iter().any(|line| matches!(*line, [[left,0],[right,0]]
        if *left<0 && *right>0)),
        "{name} common base"
    );
}

fn check_resistors(component: &Component, name: &str) {
    let mut axes = Vec::new();
    for graphic in &component.artwork.graphics {
        if graphic.style == IEC_STYLE
            && let Geometry::Rectangle { start, end } = &graphic.geometry
        {
            let width = start[0].abs_diff(end[0]);
            let height = start[1].abs_diff(end[1]);
            assert_eq!(width.max(height), 3 * width.min(height), "{name} resistor");
            axes.push(width > height);
        }
    }
    axes.sort_unstable();
    assert_eq!(
        axes,
        [false, true],
        "{name} vertical shunt and horizontal input"
    );
}
