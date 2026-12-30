use super::super::{Asset, Path, files};
use super::powerpak::close;
use tiara_parts::Pad;

const TSOT: &str = "ONSemi_TSOT-23-6_419BL_2.95x1.5mm_P0.95mm";
const FULL_PAK: &str = "Infineon_TO-220F-5_117P_StaggerEven_Vertical";

// The loaded pads and the raw text with its whitespace collapsed.
fn load(name: &str) -> Result<(Vec<Pad>, String), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../libraries/kicad/TIARA.pretty")
        .join(format!("{name}.kicad_mod"));
    let items = files::load(&path, None)?;
    let Asset::Footprint(model) = &items.first().ok_or("missing footprint")?.asset else {
        return Err(format!("{name} is not a footprint"));
    };
    let text = std::fs::read_to_string(&path).map_err(|error| format!("{name}: {error}"))?;
    let compact = text.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok((model.pads.clone(), compact))
}

fn find<'a>(pads: &'a [Pad], number: &str) -> Result<&'a Pad, String> {
    pads.iter()
        .find(|pad| pad.number == number)
        .ok_or_else(|| format!("missing pad {number}"))
}

// Checks the copper outline, which must be the same on every copper layer.
fn check_copper(pad: &Pad, shape: &str, position: [f64; 2], size: [f64; 2]) {
    let number = &pad.number;
    assert_eq!(pad.shape, shape, "pad {number} shape");
    assert!(close(pad.position_mm, position), "pad {number} position");
    assert!(close(pad.size_mm, size), "pad {number} size");
    assert!(
        pad.angle.abs() < 1e-6 && close(pad.offset_mm, [0.0; 2]),
        "pad {number} orientation or offset"
    );
    assert!(
        !pad.has_shape_overrides && pad.copper_faces.is_empty(),
        "pad {number} has other copper"
    );
}

// Every pad has exactly these layers, and nothing else uses copper, mask or
// paste. The footprint's own layer entry is the one further use of copper.
fn check_layers(text: &str, pads: usize, layers: &str, paste: usize) {
    let entry = format!("(layers {layers})");
    for (needle, expected) in [
        ("(pad ", pads),
        (entry.as_str(), pads),
        (".Cu\"", pads + 1),
        (".Mask\"", pads),
        (".Paste\"", paste),
        // Mask and paste margins come from the board, not from overrides.
        ("(solder_", 0),
    ] {
        assert_eq!(text.matches(needle).count(), expected, "{needle} uses");
    }
}

// Whether a graphic starting with this geometry is on the given layer.
fn has_graphic(text: &str, geometry: &str, layer: &str) -> bool {
    let layer = format!("(layer \"{layer}\")");
    text.split("(fp_")
        .skip(1)
        .any(|graphic| graphic.starts_with(geometry) && graphic.contains(&layer))
}

fn check_courtyard(text: &str, geometry: &str) {
    assert_eq!(text.matches(".CrtYd\"").count(), 1, "courtyard count");
    assert!(has_graphic(text, geometry, "F.CrtYd"), "courtyard size");
}

#[test]
fn tsot_419bl_keeps_its_land_pattern() -> Result<(), String> {
    let (pads, text) = load(TSOT)?;
    assert_eq!(pads.len(), 6);
    // Counter-clockwise from the upper left; Y grows downwards.
    for (number, position) in [
        ("1", [-1.3, -0.95]),
        ("2", [-1.3, 0.0]),
        ("3", [-1.3, 0.95]),
        ("4", [1.3, 0.95]),
        ("5", [1.3, 0.0]),
        ("6", [1.3, -0.95]),
    ] {
        let pad = find(&pads, number)?;
        check_copper(pad, "rect", position, [1.0, 0.7]);
        assert_eq!(pad.kind, "smd", "pad {number} kind");
        assert!(pad.drill_mm.is_none(), "pad {number} drill");
    }
    check_layers(&text, 6, r#""F.Cu" "F.Mask" "F.Paste""#, 6);
    check_courtyard(&text, "rect (start -2.05 -2.15) (end 2.05 1.85)");
    Ok(())
}

#[test]
fn full_pak_117p_keeps_its_staggered_holes() -> Result<(), String> {
    let (pads, text) = load(FULL_PAK)?;
    assert_eq!(pads.len(), 5);
    // Even pins are 2.055 mm in front of the odd row.
    for (number, shape, position) in [
        ("1", "roundrect", [0.0, 0.0]),
        ("2", "circle", [1.7, 2.055]),
        ("3", "circle", [3.4, 0.0]),
        ("4", "circle", [5.1, 2.055]),
        ("5", "circle", [6.8, 0.0]),
    ] {
        let pad = find(&pads, number)?;
        check_copper(pad, shape, position, [2.1; 2]);
        assert_eq!(pad.kind, "thru_hole", "pad {number} kind");
        assert!(
            pad.drill_mm.is_some_and(|drill| close(drill, [1.6; 2])),
            "pad {number} drill"
        );
    }
    // The corner ratio of 0.45 applies to the 2.1 mm side.
    let radius = find(&pads, "1")?
        .corner_radius_mm
        .ok_or("pad 1 has no corner radius")?;
    assert!(0.45f64.mul_add(-2.1, radius).abs() < 1e-6, "pad 1 corners");

    // Through-hole pads open the mask on both sides and take no paste.
    check_layers(&text, 5, r#""*.Cu" "*.Mask""#, 0);
    check_courtyard(&text, "rect (start -2.5 -4.95) (end 9.3 3.4)");
    Ok(())
}

#[test]
fn full_pak_117p_keeps_its_rear_face_and_step() -> Result<(), String> {
    let (_, text) = load(FULL_PAK)?;
    // The mounting face is 4.225 mm behind the odd pins, away from the even
    // pins, and the 4.70 mm deep body ends 0.475 mm in front of them.
    let body = "poly (pts (xy -1.665 -4.225) (xy 8.465 -4.225) \
                (xy 8.465 0.475) (xy -0.665 0.475) (xy -1.665 -0.525) )";
    assert!(has_graphic(&text, body, "F.Fab"), "body outline");
    // The step is 2.70 mm in front of the mounting face, across the body.
    let step = "line (start -1.665 -1.525) (end 8.465 -1.525)";
    assert!(has_graphic(&text, step, "F.Fab"), "body step");
    // The silkscreen marks the mounting face 0.12 mm outside the body.
    let rear = "line (start -1.785 -4.345) (end 8.585 -4.345)";
    assert!(has_graphic(&text, rear, "F.SilkS"), "rear silkscreen");
    Ok(())
}

#[test]
fn zetex_sot23_keeps_its_minimum_pads() -> Result<(), String> {
    let (pads, text) = load("Zetex_SOT-23_MinimumPads")?;
    assert_eq!(pads.len(), 3);
    // Pins 1 and 2 share the left column; Y grows downwards.
    for (number, position) in [
        ("1", [-1.05, -0.95]),
        ("2", [-1.05, 0.95]),
        ("3", [1.05, 0.0]),
    ] {
        let pad = find(&pads, number)?;
        check_copper(pad, "rect", position, [1.0; 2]);
        assert_eq!(pad.kind, "smd", "pad {number} kind");
        assert!(pad.drill_mm.is_none(), "pad {number} drill");
    }

    // The source drawing gives the 1.9 mm pitch and 2.1 mm row spacing.
    let (one, two, three) = (find(&pads, "1")?, find(&pads, "2")?, find(&pads, "3")?);
    let spacing = [
        three.position_mm[0] - one.position_mm[0],
        two.position_mm[1] - one.position_mm[1],
    ];
    assert!(close(spacing, [2.1, 1.9]), "row spacing or pitch");
    // The 1.0 mm lands leave 1.1 mm between the rows and 0.9 mm between pins.
    let gaps = [
        spacing[0] - f64::midpoint(one.size_mm[0], three.size_mm[0]),
        spacing[1] - f64::midpoint(one.size_mm[1], two.size_mm[1]),
    ];
    assert!(close(gaps, [1.1, 0.9]), "copper gaps");

    check_layers(&text, 3, r#""F.Cu" "F.Mask" "F.Paste""#, 3);
    // The triangle left of pad 1 points at its centre line.
    let marker = "poly (pts (xy -1.93 -0.95) (xy -2.26 -1.19) (xy -2.26 -0.71) )";
    assert!(has_graphic(&text, marker, "F.SilkS"), "pin 1 marker");
    check_courtyard(&text, "rect (start -1.8 -1.8) (end 1.8 1.8)");
    Ok(())
}

#[test]
fn sc70_an826_keeps_its_minimum_pads() -> Result<(), String> {
    let (pads, text) = load("Vishay_SC-70-3_AN826")?;
    assert_eq!(pads.len(), 3);
    // Pins 1 and 2 are on the left, pin 3 is centred on the right.
    for (number, position) in [
        ("1", [-0.8965, -0.622]),
        ("2", [-0.8965, 0.622]),
        ("3", [0.8965, 0.0]),
    ] {
        let pad = find(&pads, number)?;
        check_copper(pad, "rect", position, [0.65, 0.56]);
        assert_eq!(pad.kind, "smd", "pad {number} kind");
        assert!(pad.drill_mm.is_none(), "pad {number} drill");
    }

    // Column spacing in X and lead pitch in Y, then the copper gaps left
    // between the equally sized pads.
    let first = find(&pads, "1")?;
    let columns = find(&pads, "3")?.position_mm[0] - first.position_mm[0];
    let pitch = find(&pads, "2")?.position_mm[1] - first.position_mm[1];
    assert!(close([columns, pitch], [1.793, 1.244]), "pad pitch");
    let gaps = [columns - first.size_mm[0], pitch - first.size_mm[1]];
    assert!(close(gaps, [1.143, 0.684]), "pad gaps");

    check_layers(&text, 3, r#""F.Cu" "F.Mask" "F.Paste""#, 3);
    check_courtyard(&text, "rect (start -1.48 -1.35) (end 1.48 1.35)");
    // The silkscreen triangle points down at pad 1 from above it.
    let marker = "poly (pts (xy -1.15 -1.11) (xy -1.29 -1.28) (xy -1.01 -1.28) )";
    assert!(has_graphic(&text, marker, "F.SilkS"), "pin 1 marker");
    // The body outline is chamfered at the pin 1 corner only.
    let body = "poly (pts (xy -0.325 -1) (xy 0.625 -1) (xy 0.625 1) \
                (xy -0.625 1) (xy -0.625 -0.7) )";
    assert!(has_graphic(&text, body, "F.Fab"), "body outline");
    Ok(())
}

#[test]
fn to220ab_92506_keeps_its_land_pattern() -> Result<(), String> {
    let (pads, text) = load("Vishay_TO-220AB_92506_Vertical")?;
    assert_eq!(pads.len(), 3);
    // One straight row from pin 1 at the origin; only pin 1 is rectangular.
    for (number, shape, position) in [
        ("1", "rect", [0.0, 0.0]),
        ("2", "oval", [2.54, 0.0]),
        ("3", "oval", [5.08, 0.0]),
    ] {
        let pad = find(&pads, number)?;
        check_copper(pad, shape, position, [1.9, 2.6]);
        assert_eq!(pad.kind, "thru_hole", "pad {number} kind");
        assert!(
            pad.drill_mm.is_some_and(|drill| close(drill, [1.4; 2])),
            "pad {number} drill"
        );
    }
    // The 2.54 mm pitch less the 1.9 mm pad width leaves 0.64 mm of gap.
    for (left, right) in [("1", "2"), ("2", "3")] {
        let (first, second) = (find(&pads, left)?, find(&pads, right)?);
        let pitch = second.position_mm[0] - first.position_mm[0];
        let gap = pitch - f64::midpoint(first.size_mm[0], second.size_mm[0]);
        assert!(
            close([pitch, gap], [2.54, 0.64]),
            "pads {left} and {right} pitch or gap"
        );
    }
    // The drill is the finished size, so its limits are stated on the drawing.
    let hole = r#"text user "FINISHED PTH 1.40+/-0.05;"#;
    assert!(has_graphic(&text, hole, "Cmts.User"), "finished hole note");

    // Through-hole pads open the mask on both sides and take no paste.
    check_layers(&text, 3, r#""*.Cu" "*.Mask""#, 0);
    check_courtyard(&text, "rect (start -3.15 -3.75) (end 8.25 2.4)");

    // The tab is on the negative Y side of the body.
    let body = "rect (start -2.64 -3.225) (end 7.72 1.857)";
    assert!(has_graphic(&text, body, "F.Fab"), "body outline");
    let tab = "line (start -2.64 -1.885) (end 7.72 -1.885)";
    assert!(has_graphic(&text, tab, "F.Fab"), "tab line");

    // The only silkscreen polygon is the filled triangle pointing at pin 1.
    let marker = "poly (pts (xy -1.35 0) (xy -1.95 -0.4) (xy -1.95 0.4) ) \
                  (stroke (width 0.12) (type solid) ) (fill yes)";
    assert_eq!(text.matches("(fp_poly ").count(), 1, "marker count");
    assert!(has_graphic(&text, marker, "F.SilkS"), "pin 1 marker");
    Ok(())
}
