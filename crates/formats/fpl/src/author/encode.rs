//! Encode one verified pad stack with a common identity and drill size.
use super::{Land, MAX_MM, MM_PER_MIL, Package, TOLERANCE_MM, invalid, mil, record, wire};
use crate::{FootprintRecord, LayerShape, Record};
use std::collections::BTreeSet;
use std::io::Result;
use tiara_parts::{CopperFace, Footprint};

fn layer(name: &str) -> Result<&'static str> {
    match name {
        "F.Cu" => Ok("TOP"),
        "B.Cu" => Ok("BOTTOM"),
        "In1.Cu" => Ok("IN1"),
        "F.Mask" => Ok("SMTOP"),
        "B.Mask" => Ok("SMBOTTOM"),
        "F.Paste" => Ok("SPTOP"),
        "B.Paste" => Ok("SPBOTTOM"),
        _ => Err(invalid(&format!("Unsupported FPL layer: {name}"))),
    }
}

fn layers(pad: &Land) -> Result<Vec<&'static str>> {
    if !(1..=7).contains(&pad.layers.len()) {
        return Err(invalid("Expected one to seven FPL layers"));
    }
    let mut names = Vec::new();
    let mut seen = BTreeSet::new();
    for face in &pad.layers {
        let name = layer(&face.layer)?;
        if !seen.insert(name) {
            return Err(invalid("Duplicate FPL pad layer"));
        }
        names.push(name);
    }
    let top = seen.contains("TOP");
    let bottom = seen.contains("BOTTOM");
    if pad.drill_mm.is_some() {
        if !top || !bottom {
            return Err(invalid("A through pad requires both outer copper faces"));
        }
        names.extend(["DRILLD", "DRILLT"]);
    } else if top == bottom
        || seen.contains("IN1")
        || pad.layers.iter().any(|face| {
            !face.layer.starts_with(if top { "F." } else { "B." })
                || face.layer.ends_with(".Cu") && face.offset_mm.iter().any(|&v| v != 0.)
        })
    {
        return Err(invalid(
            "A surface pad needs one centred copper face and matching side layers",
        ));
    }
    Ok(names)
}

fn positive(mm: f64) -> Result<()> {
    if !(mm > 0. && mm <= MAX_MM) {
        return Err(invalid("Invalid FPL pad or drill dimension"));
    }
    Ok(())
}

fn point(out: &mut Vec<u8>, [x, y]: [f64; 2]) -> Result<()> {
    out.extend(mil(x)?.to_le_bytes());
    out.extend(mil(y)?.to_le_bytes());
    Ok(())
}

fn shape(out: &mut Vec<u8>, pad: &Land, face: &CopperFace, hole: f32) -> Result<&'static str> {
    let [width, height] = face.size_mm;
    positive(width)?;
    positive(height)?;
    if face.corner_radius_mm.is_some()
        || face
            .offset_mm
            .iter()
            .any(|&v| !(-MAX_MM..=MAX_MM).contains(&v))
    {
        return Err(invalid("Unsupported corner radius or offset"));
    }
    let [x, y] = std::array::from_fn(|i| pad.at_mm[i] + face.offset_mm[i]);
    match face.shape.as_str() {
        "circle" if (width - height).abs() <= 1e-9 => {
            point(out, [x, y])?;
            out.extend(mil(width / 2.)?.to_le_bytes());
            out.extend(hole.to_le_bytes());
            Ok("TSLFilledCircle")
        }
        "rect" => {
            point(out, [x - width / 2., y - height / 2.])?;
            point(out, [x + width / 2., y + height / 2.])?;
            out.extend(hole.to_le_bytes());
            out.push(0); // Plain rectangle, no unverified corner style.
            Ok("TSLFilledRect")
        }
        _ => Err(invalid("FPL requires a circle or axis-aligned rectangle")),
    }
}

pub(super) fn pad(pad: &Land, out: &mut Vec<Record>) -> Result<()> {
    let names = layers(pad)?;
    let (tag, hole) = if let Some(drill) = pad.drill_mm {
        positive(drill)?;
        ("TPad", mil(drill / 2.)?)
    } else {
        ("TSmdPad", 0.)
    };
    let mut header = Vec::new();
    wire::put_text(&mut header, &pad.number, true)?;
    header.push(1);
    wire::put_text(&mut header, &names.join("\r\n"), true)?;
    out.push(record(tag, 2, header));
    for (index, name) in names.into_iter().enumerate() {
        let mut data = Vec::new();
        wire::put_text(&mut data, &pad.number, true)?;
        wire::put_text(&mut data, name, true)?;
        let kind = if let Some(face) = pad.layers.get(index) {
            shape(&mut data, pad, face, hole)?
        } else {
            // DRILLD and DRILLT describe the same circular bore.
            point(&mut data, pad.at_mm)?;
            data.extend(hole.to_le_bytes());
            data.extend(hole.to_le_bytes());
            "TSLFilledCircle"
        };
        out.push(record(kind, 2, data));
    }
    Ok(())
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= TOLERANCE_MM
}

fn same_face(face: &CopperFace, at: [f64; 2], shape: &LayerShape) -> bool {
    let (center, size) = match *shape {
        LayerShape::FilledCircle { center, radius } if face.shape == "circle" => {
            (center.map(f64::from), [2. * f64::from(radius); 2])
        }
        LayerShape::FilledRect {
            first,
            second,
            style: 0,
        } if face.shape == "rect" => {
            let first = first.map(f64::from);
            let second = second.map(f64::from);
            (
                std::array::from_fn(|i| first[i].midpoint(second[i])),
                std::array::from_fn(|i| second[i] - first[i]),
            )
        }
        _ => return false,
    };
    (0..2).all(|i| {
        size[i] > 0.0
            && close(size[i] * MM_PER_MIL, face.size_mm[i])
            && close(center[i].mul_add(MM_PER_MIL, -at[i]), face.offset_mm[i])
    })
}

pub(super) fn verify(package: &Package, model: &Footprint, parsed: &FootprintRecord) -> Result<()> {
    if model.pads.len() != package.pads.len() {
        return Err(invalid("FPL changed the pad count"));
    }
    for ((original, pad), record) in package.pads.iter().zip(&model.pads).zip(&parsed.pads) {
        let drill_matches = match (pad.drill_mm, original.drill_mm) {
            (None, None) => true,
            (Some(d), Some(expected)) => close(d[0], expected) && close(d[1], expected),
            _ => false,
        };
        if !drill_matches
            || original.number != pad.number
            || !(0..2).all(|i| close(original.at_mm[i], pad.position_mm[i]))
            || !original
                .layers
                .iter()
                .map(|face| &face.layer)
                .eq(&pad.layers)
            || original
                .layers
                .iter()
                .zip(&record.stack().layers)
                .any(|(face, layer)| !same_face(face, pad.position_mm, &layer.shape))
        {
            return Err(invalid(&format!(
                "Pad {} loses identity or more than 0.001 mil in FPL",
                original.number
            )));
        }
    }
    Ok(())
}
