use super::super::{Asset, Path, files};
use super::powerpak::close;
use tiara_parts::Pad;

const TOL: f64 = 1e-6;

// Number, role and position of each contact.
type Contact = (&'static str, &'static str, [f64; 2]);

const TSOP_CONTACTS: [Contact; 6] = [
    ("1", "drain", [-1.1, -0.95]),
    ("2", "drain", [-1.1, 0.0]),
    ("3", "gate", [-1.1, 0.95]),
    ("4", "source", [1.1, 0.95]),
    ("5", "drain", [1.1, 0.0]),
    ("6", "drain", [1.1, -0.95]),
];

const IR_SO_CONTACTS: [Contact; 8] = [
    ("1", "source", [-2.34, -1.905]),
    ("2", "source", [-2.34, -0.635]),
    ("3", "source", [-2.34, 0.635]),
    ("4", "gate", [-2.34, 1.905]),
    ("5", "drain", [2.34, 1.905]),
    ("6", "drain", [2.34, 0.635]),
    ("7", "drain", [2.34, -0.635]),
    ("8", "drain", [2.34, -1.905]),
];

const EPC_CONTACTS: [Contact; 4] = [
    ("1", "gate", [-0.225, -0.225]),
    ("2", "source", [-0.225, 0.225]),
    ("3", "drain", [0.225, -0.225]),
    ("4", "source", [0.225, 0.225]),
];

// Supplies the parsed pads and the raw text, which holds the mask margins,
// corner ratios and outlines.
fn with_footprint(
    name: &str,
    check: impl FnOnce(&[Pad], &str) -> Result<(), String>,
) -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/TIARA.pretty")
        .join(format!("{name}.kicad_mod"));
    let items = files::load(&path, None)?;
    let Asset::Footprint(model) = &items.first().ok_or("missing footprint")?.asset else {
        return Err(format!("{name} is not a footprint"));
    };
    for pad in &model.pads {
        assert!(
            pad.kind == "smd"
                && pad.drill_mm.is_none()
                && pad.copper_faces.is_empty()
                && close(pad.offset_mm, [0.0; 2])
                && pad.angle.abs() < TOL,
            "{name} pad {:?} is not a plain surface pad",
            pad.number
        );
    }
    let text = std::fs::read_to_string(&path).map_err(|error| format!("{name}: {error}"))?;
    check_markings(&text, name);
    check(&model.pads, &text)
}

// These packages mark pad 1 at the upper left in the board's top view.
fn check_markings(text: &str, name: &str) {
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let tsop = name.starts_with("Infineon_TSOP");
    let (marker, chamfer) = if tsop {
        (
            "(xy -1.15 -1.56) (xy -1.45 -1.86) (xy -1.45 -1.56)",
            "(xy -0.8125 -1.05)",
        )
    } else if name.starts_with("onsemi_SOIC") {
        (
            "(xy -2.8 -2.56) (xy -3.1 -2.86) (xy -3.1 -2.56)",
            "(xy -1.95 -1.475)",
        )
    } else if name.starts_with("Infineon_SOIC") {
        (
            "(xy -2.34 -2.56) (xy -2.64 -2.86) (xy -2.64 -2.56)",
            "(xy -1.95 -1.475)",
        )
    } else {
        (
            "(xy -0.89 -0.59) (xy -0.59 -0.89) (xy -0.59 -0.59)",
            "(start -0.3 -0.45) (end -0.45 -0.3)",
        )
    };
    let mut silk = false;
    let mut fab = false;
    for block in compact.split("(fp_").skip(1) {
        let layer = block
            .split_once("(layer \"")
            .and_then(|(_, tail)| tail.split_once('"'))
            .map(|(layer, _)| layer);
        match layer {
            Some("F.SilkS") => silk |= block.contains(marker),
            Some("F.Fab") => fab |= block.contains(chamfer),
            Some("F.CrtYd") => {}
            _ => panic!("{name} unexpected graphic on {layer:?}"),
        }
    }
    assert!(silk && fab, "{name} pin 1 marking and chamfer");
    assert!(
        !text.contains("(solder_paste_margin"),
        "{name} paste override"
    );
    assert_eq!(
        text.matches("(solder_mask_margin").count(),
        if name.starts_with("EPC_") { 4 } else { 0 },
        "{name} mask overrides"
    );
}

fn only<'a>(pads: &'a [Pad], number: &str) -> Result<&'a Pad, String> {
    let mut found = pads.iter().filter(|pad| pad.number == number);
    match (found.next(), found.next()) {
        (Some(pad), None) => Ok(pad),
        _ => Err(format!("pad {number} must occur once")),
    }
}

fn exactly_on(pad: &Pad, layers: &[&str]) -> bool {
    pad.layers.len() == layers.len()
        && layers
            .iter()
            .all(|layer| pad.layers.iter().any(|found| found.as_str() == *layer))
}

fn numbers<const N: usize>(block: &str, key: &str) -> Result<[f64; N], String> {
    block
        .split_once(&format!("({key} "))
        .and_then(|(_, rest)| rest.split_once(')'))
        .and_then(|(body, _)| {
            body.split_ascii_whitespace()
                .map(|value| value.parse::<f64>().ok())
                .collect::<Option<Vec<_>>>()
        })
        .and_then(|values| values.try_into().ok())
        .ok_or_else(|| format!("missing or invalid {key}"))
}

// Half extents of a closed rectangular courtyard centred on the origin,
// drawn as one rectangle or as four lines.
fn courtyard(text: &str) -> Result<[f64; 2], String> {
    let mut edges = Vec::new();
    for block in text.split("(fp_").skip(1) {
        let layer = block
            .split_once("(layer \"")
            .and_then(|(_, rest)| rest.split_once('"'))
            .map(|(layer, _)| layer);
        if layer != Some("F.CrtYd") {
            continue;
        }
        let start = numbers::<2>(block, "start")?;
        let end = numbers::<2>(block, "end")?;
        if block.starts_with("rect") {
            let across = [end[0], start[1]];
            let down = [start[0], end[1]];
            edges.extend([[start, across], [across, end], [end, down], [down, start]]);
        } else {
            edges.push([start, end]);
        }
    }
    if edges.len() != 4 {
        return Err(format!("{} courtyard edges", edges.len()));
    }
    let half = edges[0][0].map(f64::abs);
    let points: Vec<[f64; 2]> = edges.iter().flatten().copied().collect();
    for &point in &points {
        assert!(close(point.map(f64::abs), half), "courtyard is off centre");
        let meeting = points.iter().filter(|&&other| close(other, point)).count();
        assert_eq!(meeting, 2, "courtyard is open at {point:?}");
    }
    let mut sides = [false; 4];
    for [start, end] in &edges {
        let vertical = (start[0] - end[0]).abs() < TOL;
        let horizontal = (start[1] - end[1]).abs() < TOL;
        assert_ne!(
            vertical, horizontal,
            "zero-length or diagonal courtyard edge"
        );
        let axis = usize::from(horizontal);
        sides[axis * 2 + usize::from(start[axis].is_sign_positive())] = true;
    }
    assert_eq!(sides, [true; 4], "missing courtyard side");
    Ok(half)
}

#[test]
fn irfts9342_tsop_6_keeps_the_vendor_minimum_lands() -> Result<(), String> {
    check_rectangular_lands(
        "Infineon_TSOP-6_1.625x2.9mm_P0.95mm",
        &TSOP_CONTACTS,
        [1.06, 0.65],
        [1.625, 2.9],
    )
}

#[test]
fn ir_so_8_keeps_the_recommended_lands_and_pitch() -> Result<(), String> {
    // All three IR drawings specify 6.46 mm across the outer pad edges.
    check_rectangular_lands(
        "Infineon_SOIC-8_3.9x4.9mm_P1.27mm",
        &IR_SO_CONTACTS,
        [1.78, 0.72],
        [4.0, 5.0],
    )
}

#[test]
fn onsemi_751eb_keeps_the_recommended_lands_and_pitch() -> Result<(), String> {
    // The 5.60 mm dimension on 751EB runs between pad row centres.
    let contacts =
        IR_SO_CONTACTS.map(|(number, role, [x, y])| (number, role, [2.8 * x.signum(), y]));
    check_rectangular_lands(
        "onsemi_SOIC-8_3.9x4.9mm_P1.27mm",
        &contacts,
        [1.75, 0.65],
        [4.0, 5.0],
    )
}

fn check_rectangular_lands(
    name: &str,
    contacts: &[Contact],
    size: [f64; 2],
    body: [f64; 2],
) -> Result<(), String> {
    with_footprint(name, |pads, text| {
        assert_eq!(pads.len(), contacts.len());
        if contacts.len() == 8 {
            assert!(text.contains(r#"(model "${KICAD10_3DMODEL_DIR}/Package_SO.3dshapes/SOIC-8_3.9x4.9mm_P1.27mm.step""#), "{name} SOIC-8 model");
        }
        let outline = courtyard(text)?;
        for (number, role, position) in contacts.iter().copied() {
            let pad = only(pads, number)?;
            assert!(close(pad.position_mm, position), "{role} {number} position");
            assert!(close(pad.size_mm, size), "{role} {number} size");
            assert_eq!(pad.shape, "rect", "{role} {number}");
            assert!(!pad.has_shape_overrides, "{role} {number} overrides");
            // The full land is copper, mask opening and stencil aperture.
            assert!(
                exactly_on(pad, &["F.Cu", "F.Mask", "F.Paste"]),
                "{role} {number} layers"
            );
            for (axis, limit) in outline.into_iter().enumerate() {
                let edge = pad.position_mm[axis].abs() + pad.size_mm[axis] / 2.0;
                assert!(limit - edge >= 0.25 - TOL, "{role} {number} courtyard");
            }
        }
        for (limit, body) in outline.into_iter().zip(body) {
            assert!(limit - body / 2.0 >= 0.25 - TOL, "body courtyard");
        }
        Ok(())
    })
}

#[test]
fn epc_bga_4_keeps_contacts_and_one_aperture_per_contact() -> Result<(), String> {
    with_footprint("EPC_BGA-4_0.9x0.9mm_Layout2x2_P0.45mm", |pads, _| {
        // Four contacts and four separate stencil apertures.
        assert_eq!(pads.len(), 2 * EPC_CONTACTS.len());
        for (number, role, position) in EPC_CONTACTS {
            let pad = only(pads, number)?;
            assert!(close(pad.position_mm, position), "{role} {number} position");
            assert!(close(pad.size_mm, [0.225; 2]), "{role} {number} size");
            assert_eq!(pad.shape, "circle", "{role} {number}");
            assert!(
                exactly_on(pad, &["F.Cu", "F.Mask"]),
                "{role} {number} layers"
            );

            let apertures: Vec<_> = pads
                .iter()
                .filter(|pad| pad.number.is_empty() && close(pad.position_mm, position))
                .collect();
            let [aperture] = apertures.as_slice() else {
                return Err(format!("{role} {number}: {} apertures", apertures.len()));
            };
            assert!(
                close(aperture.size_mm, [0.25; 2]),
                "{role} {number} aperture size"
            );
            assert_eq!(aperture.shape, "roundrect", "{role} {number} aperture");
            assert!(
                exactly_on(aperture, &["F.Paste"]),
                "{role} {number} aperture layers"
            );
        }
        Ok(())
    })
}

#[test]
fn epc_bga_4_keeps_mask_opening_stencil_radius_and_courtyard() -> Result<(), String> {
    with_footprint("EPC_BGA-4_0.9x0.9mm_Layout2x2_P0.45mm", |_, text| {
        let (mut openings, mut apertures) = (0, 0);
        for block in text.split("(pad ").skip(1) {
            let [size, _] = numbers::<2>(block, "size")?;
            if block.starts_with("\"\"") {
                let [ratio] = numbers::<1>(block, "roundrect_rratio")?;
                let radius = ratio * size;
                assert!((radius - 0.06).abs() < TOL, "stencil radius {radius}");
                apertures += 1;
            } else {
                let [margin] = numbers::<1>(block, "solder_mask_margin")?;
                let opening = size + margin + margin;
                // 0.2 +0.02/-0.01 mm, with copper running under the mask.
                assert!((0.19..=0.22).contains(&opening), "mask opening {opening}");
                assert!(opening < size, "the mask must define the land");
                openings += 1;
            }
        }
        assert_eq!((openings, apertures), (4, 4));

        // Clearance is measured from the largest body, 0.93 mm wide.
        for limit in courtyard(text)? {
            assert!(limit - 0.93 / 2.0 >= 1.0 - TOL, "courtyard {limit}");
        }
        Ok(())
    })
}
