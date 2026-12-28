//! Pad records use local coordinates and a back-to-front copper bit mask.
use super::{Reader, degrees, end, invalid, quoted, string, token};
use crate::dimensions;
use std::io::Result;
use tiara_parts::Pad;

impl Reader<'_> {
    pub(super) fn pad(&mut self) -> Result<Pad> {
        let (mut shape, mut drill, mut attributes, mut at) = (None, None, None, None);
        loop {
            let (key, data) = self.next("$EndPAD")?;
            match key {
                "Sh" if shape.is_none() => shape = Some(self.shape(data)?),
                "Dr" if drill.is_none() => drill = Some(self.drill(data)?),
                "At" if attributes.is_none() => attributes = Some(pad_layers(data)?),
                "Po" if at.is_none() => {
                    let mut values = data.split_whitespace();
                    at = Some(self.pair(&mut values)?);
                    end(&mut values)?;
                }
                "Ne" => {
                    let (code, name) = data
                        .split_once(char::is_whitespace)
                        .ok_or_else(|| invalid("Malformed pad net"))?;
                    if code != "0" || !string(name.trim_start())?.is_empty() {
                        return Err(invalid("Unsupported board net on library pad"));
                    }
                }
                "$EndPAD" if data.is_empty() => break,
                _ => {
                    return Err(invalid(format!(
                        "Unsupported or duplicate pad record {key}"
                    )));
                }
            }
        }
        let (kind, layers) = attributes.ok_or_else(|| invalid("Missing pad At"))?;
        let (drill_mm, offset_mm) = drill.ok_or_else(|| invalid("Missing pad Dr"))?;
        if drill_mm.is_some() != matches!(kind, "thru_hole" | "np_thru_hole") {
            return Err(invalid(format!("Inconsistent {kind} pad drill")));
        }
        let shape = shape.ok_or_else(|| invalid("Missing pad Sh"))?;
        Ok(Pad {
            number: shape.number,
            kind: kind.into(),
            shape: shape.name.into(),
            position_mm: at.ok_or_else(|| invalid("Missing pad Po"))?,
            angle: shape.angle,
            size_mm: shape.size,
            offset_mm,
            corner_radius_mm: None,
            has_shape_overrides: false,
            copper_faces: Vec::new(),
            drill_mm,
            layers,
        })
    }

    fn shape(&self, data: &str) -> Result<Shape> {
        let (number, remaining) = quoted(data)?;
        let mut values = remaining.split_whitespace();
        let name = match token(&mut values)? {
            "C" => "circle",
            "R" => "rect",
            "O" => "oval",
            "T" => return Err(invalid(format!("Unsupported trapezoid on pad {number}"))),
            other => {
                return Err(invalid(format!(
                    "Unsupported shape {other} on pad {number}"
                )));
            }
        };
        let [x, y] = self.pair(&mut values)?;
        if !matches!(self.pair(&mut values)?, [0.0, 0.0]) {
            return Err(invalid(format!("Unsupported pad {number} shape delta")));
        }
        let angle = degrees(token(&mut values)?)?;
        end(&mut values)?;
        Ok(Shape {
            number,
            name,
            size: dimensions(x, y)?,
            angle,
        })
    }

    fn drill(&self, data: &str) -> Result<(Option<[f64; 2]>, [f64; 2])> {
        let mut values = data.split_whitespace();
        let diameter = self.distance(token(&mut values)?)?;
        if diameter < 0.0 {
            return Err(invalid("Negative drill diameter"));
        }
        let offset = self.pair(&mut values)?;
        let size = match values.next() {
            None => [diameter; 2],
            Some("O") => self.pair(&mut values)?,
            Some(other) => return Err(invalid(format!("Unsupported drill shape {other}"))),
        };
        end(&mut values)?;
        let drill = if matches!(size, [0.0, 0.0]) && diameter == 0.0 {
            None
        } else {
            Some(dimensions(size[0], size[1])?)
        };
        Ok((drill, offset))
    }
}

struct Shape {
    number: String,
    name: &'static str,
    size: [f64; 2],
    angle: f64,
}

fn pad_layers(data: &str) -> Result<(&'static str, Vec<String>)> {
    let mut values = data.split_whitespace();
    let kind = match token(&mut values)? {
        "STD" => "thru_hole",
        "HOLE" => "np_thru_hole",
        "SMD" => "smd",
        "CONN" => "connect",
        other => return Err(invalid(format!("Unsupported pad type {other}"))),
    };
    token(&mut values)?; // unused legacy attribute
    let mask = u32::from_str_radix(token(&mut values)?, 16)
        .map_err(|_| invalid("Invalid pad layer mask"))?;
    end(&mut values)?;
    if mask == 0 || mask >> 28 != 0 {
        return Err(invalid(format!("Unsupported pad layer mask {mask:08X}")));
    }
    let mut layers = Vec::new();
    match mask & 0xFFFF {
        0xFFFF => layers.push("*.Cu".into()),
        0x8001 => layers.push("F&B.Cu".into()),
        0x8000 => layers.push("F.Cu".into()),
        1 => layers.push("B.Cu".into()),
        0 if kind == "np_thru_hole" => (),
        0 => return Err(invalid(format!("Missing copper for {kind} pad"))),
        _ => return Err(invalid(format!("Ambiguous inner copper mask {mask:08X}"))),
    }
    for (shift, suffix) in [(22, "Mask"), (18, "Paste"), (20, "SilkS"), (16, "Adhes")] {
        match (mask >> shift) & 3 {
            1 => layers.push(format!("B.{suffix}")),
            2 => layers.push(format!("F.{suffix}")),
            3 => layers.push(format!("*.{suffix}")),
            _ => (),
        }
    }
    for (bit, layer) in [
        (24, "Dwgs.User"),
        (25, "Cmts.User"),
        (26, "Eco1.User"),
        (27, "Eco2.User"),
    ] {
        if mask & (1 << bit) != 0 {
            layers.push(layer.into());
        }
    }
    Ok((kind, layers))
}
