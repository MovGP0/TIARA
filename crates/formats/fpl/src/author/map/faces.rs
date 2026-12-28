use super::{Pad, Result, Warnings, bounded, invalid, positive};
use std::collections::BTreeSet;
use tiara_parts::CopperFace;

const COPPER: [&str; 3] = ["F.Cu", "In1.Cu", "B.Cu"];
const INNER_WARNING: &str = "KiCad internal copper layers share one FPL inner layer (IN1).";

fn layers(pad: &Pad, through: bool, warnings: &mut Warnings) -> Result<BTreeSet<&'static str>> {
    let mut names = BTreeSet::new();
    for layer in &pad.layers {
        let add: &[&str] = match layer.as_str() {
            "*.Cu" if through => {
                warnings.insert(INNER_WARNING);
                &COPPER
            }
            "F&B.Cu" if through => &["F.Cu", "B.Cu"],
            "F.Cu" => &["F.Cu"],
            "B.Cu" => &["B.Cu"],
            "In1.Cu" if through => &["In1.Cu"],
            "*.Mask" if through => &["F.Mask", "B.Mask"],
            "F.Mask" => &["F.Mask"],
            "B.Mask" => &["B.Mask"],
            "*.Paste" if through => &["F.Paste", "B.Paste"],
            "F.Paste" => &["F.Paste"],
            "B.Paste" => &["B.Paste"],
            _ => return Err(invalid(&format!("Unsupported FPL pad layer {layer}"))),
        };
        for &name in add {
            if !names.insert(name) {
                return Err(invalid("Duplicate or overlapping pad layer selectors"));
            }
        }
    }
    let top = names.contains("F.Cu");
    let bottom = names.contains("B.Cu");
    if (through && !(top && bottom)) || (!through && top == bottom) {
        return Err(invalid(
            "Through pads need top and bottom copper, surface pads need exactly one copper side",
        ));
    }
    Ok(names)
}

fn primary(pad: &Pad, layer: &str) -> CopperFace {
    CopperFace {
        layer: layer.to_owned(),
        shape: pad.shape.clone(),
        corner_radius_mm: pad.corner_radius_mm,
        size_mm: pad.size_mm,
        offset_mm: pad.offset_mm,
    }
}

// FPL rectangles store axis-aligned corners, not a local rotation. A circle
// may rotate freely, but its offset about the hole must rotate with it.
fn orient(face: &mut CopperFace, angle: f64) -> Result<()> {
    let [width, height] = face.size_mm;
    let [dx, dy] = face.offset_mm;
    if !positive(face.size_mm) || !bounded(face.offset_mm) {
        return Err(invalid("Invalid or out-of-range pad dimensions or offset"));
    }
    let square = (width - height).abs() == 0.0;
    let shape = match (face.shape.as_str(), face.corner_radius_mm) {
        ("circle" | "oval", None) if square => "circle",
        ("rect", None) | ("roundrect", Some(0.0)) => "rect",
        ("roundrect", Some(radius)) if square && 2.0_f64.mul_add(radius, -width).abs() == 0.0 => {
            "circle"
        }
        _ => {
            return Err(invalid(&format!(
                "Cannot preserve {} copper on {}. FPL supports circles and axis-aligned rectangles.",
                face.shape, face.layer
            )));
        }
    };
    shape.clone_into(&mut face.shape);
    face.corner_radius_mm = None;
    // In KiCad's top view Y is down and positive rotation is anticlockwise.
    face.offset_mm = match angle.rem_euclid(360.0) {
        0.0 => [dx, dy],
        90.0 => {
            face.size_mm.swap(0, 1);
            [dy, -dx]
        }
        180.0 => [-dx, -dy],
        270.0 => {
            face.size_mm.swap(0, 1);
            [-dy, dx]
        }
        _ if shape == "circle" => {
            let (s, c) = angle.to_radians().sin_cos();
            [dx.mul_add(c, dy * s), dy.mul_add(c, -dx * s)]
        }
        _ => return Err(invalid("FPL rectangles require a multiple of 90 degrees")),
    };
    if !bounded(face.offset_mm) {
        return Err(invalid("Rotated copper offset exceeds the FPL range"));
    }
    Ok(())
}

fn copper(pad: &Pad, through: bool, names: &BTreeSet<&str>) -> Result<Vec<CopperFace>> {
    if pad.has_shape_overrides == pad.copper_faces.is_empty() {
        return Err(invalid("Incomplete or unsupported pad shape overrides"));
    }
    if !pad.copper_faces.is_empty()
        && (!through
            || pad.copper_faces.len() != COPPER.iter().filter(|n| names.contains(**n)).count())
    {
        return Err(invalid(
            "Unexpected or incomplete layer-specific copper geometry",
        ));
    }
    let mut faces = Vec::new();
    for layer in COPPER {
        if !names.contains(layer) {
            continue;
        }
        let mut face = if pad.copper_faces.is_empty() {
            primary(pad, layer)
        } else {
            let item = pad
                .copper_faces
                .iter()
                .find(|f| f.layer == layer || layer == "In1.Cu" && f.layer == "Inner.Cu")
                .ok_or_else(|| invalid(&format!("Missing {layer} copper face")))?;
            if layer == "F.Cu" && item != &primary(pad, layer) {
                return Err(invalid("Front copper conflicts with the base pad contour"));
            }
            let mut face = item.clone();
            layer.clone_into(&mut face.layer);
            face
        };
        orient(&mut face, pad.angle)?;
        faces.push(face);
    }
    Ok(faces)
}

pub(super) fn map(pad: &Pad, through: bool, warnings: &mut Warnings) -> Result<Vec<CopperFace>> {
    let names = layers(pad, through, warnings)?;
    let mut result = copper(pad, through, &names)?;
    for (layer, side) in [
        ("F.Mask", "F.Cu"),
        ("B.Mask", "B.Cu"),
        ("F.Paste", "F.Cu"),
        ("B.Paste", "B.Cu"),
    ] {
        if !names.contains(layer) {
            continue;
        }
        let mut face = result
            .iter()
            .find(|f| f.layer == side)
            .ok_or_else(|| invalid("Mask or paste has no copper on the same side"))?
            .clone();
        if layer.ends_with(".Mask") {
            warnings.insert("Mask contours match the nominal copper. KiCad mask clearances are not transferred.");
        } else {
            warnings.insert("Paste contours match the nominal copper. KiCad paste margins and ratios are not transferred.");
        }
        layer.clone_into(&mut face.layer);
        result.push(face);
    }
    Ok(result)
}
