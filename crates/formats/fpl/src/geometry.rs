//! Physical projection of checked pad stacks. Original drawing objects
//! remain in the library, including negative planes and fabrication layers.
use crate::{FootprintRecord, LayerShape, Mapper, PadLayer, PadRecord, PadStack, invalid};
use std::io;
use tiara_format_ports::ImportMapper;
use tiara_parts::{Footprint, Pad};

const MM_PER_MIL: f64 = 0.0254;
// Rectangles store independently rounded f32 corners. At typical library
// coordinates the resulting error is a fraction of a thousandth of a mil.
const EPSILON_MIL: f64 = 0.001;

struct Bounds {
    center: [f64; 2],
    size: [f64; 2],
    shape: &'static str,
}

impl LayerShape {
    fn bounds(&self) -> io::Result<Bounds> {
        let bounds = match *self {
            Self::FilledCircle { center, radius } => Bounds {
                center: center.map(f64::from),
                size: [2.0 * f64::from(radius); 2],
                shape: "circle",
            },
            Self::FilledRect {
                first,
                second,
                style,
            } => {
                let [a, b] = first.map(f64::from);
                let [c, d] = second.map(f64::from);
                Bounds {
                    center: [f64::midpoint(a, c), f64::midpoint(b, d)],
                    size: [c - a, d - b],
                    // Style 1 has no independently verified corner radius.
                    // Expose its envelope and prevent rectangular rendering.
                    shape: match style {
                        0 => "rect",
                        1 => "custom",
                        _ => return Err(invalid("Unsupported FPL rectangle style")),
                    },
                }
            }
        };
        if !bounds.center.iter().all(|v| v.is_finite())
            || !bounds.size.iter().all(|&v| v.is_finite() && v > 0.0)
        {
            return Err(invalid("Invalid FPL pad bounds"));
        }
        Ok(bounds)
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= EPSILON_MIL
}

fn bore(stack: &PadStack, copper: &PadLayer, center: [f64; 2]) -> io::Result<[f64; 2]> {
    // PCB_en.chm, footprint editor Pad and IC Wizard. A through pad has
    // a circular bore, including on a square land. Require agreement with
    // both the drill drawing and drill tape before publishing its diameter.
    let diameter = 2.0 * f64::from(copper.hole_radius_mil);
    if !diameter.is_finite() || diameter <= 0.0 {
        return Err(invalid("Missing FPL drill diameter"));
    }
    for name in ["DRILLD", "DRILLT"] {
        let layer = stack
            .layers
            .iter()
            .find(|l| l.name == name)
            .ok_or_else(|| invalid("Missing FPL drill layer"))?;
        let drawing = layer.shape.bounds()?;
        if !near(diameter, 2.0 * f64::from(layer.hole_radius_mil))
            || drawing.shape == "custom"
            || !(0..2)
                .all(|i| near(drawing.center[i], center[i]) && near(drawing.size[i], diameter))
        {
            return Err(invalid("Conflicting FPL bore and drill layer dimensions"));
        }
    }
    Ok([diameter * MM_PER_MIL; 2])
}

fn layers(stack: &PadStack) -> io::Result<Vec<String>> {
    let mut result = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for layer in &stack.layers {
        if !seen.insert(&layer.name) {
            return Err(invalid("Repeated FPL pad layer"));
        }
        let name = match layer.name.as_str() {
            "TOP" => "F.Cu",
            "BOTTOM" => "B.Cu",
            "IN1" => "In1.Cu",
            "SMTOP" => "F.Mask",
            "SMBOTTOM" => "B.Mask",
            "SPTOP" => "F.Paste",
            "SPBOTTOM" => "B.Paste",
            "DRILLD" | "DRILLT" | "GND" | "PWR" | "ADTOP" | "ADBOTTOM" => continue,
            _ => return Err(invalid("Unsupported FPL pad layer")),
        };
        result.push(name.to_owned());
    }
    Ok(result)
}

impl PadRecord {
    fn physical(&self, origin: [f32; 2]) -> io::Result<Pad> {
        let stack = self.stack();
        let layers = layers(stack)?;
        let find = |name| stack.layers.iter().find(|l| l.name == name);
        let top = find("TOP");
        let bottom = find("BOTTOM");
        let copper = top
            .or(bottom)
            .ok_or_else(|| invalid("FPL stack has no outer copper"))?;
        let bounds = copper.shape.bounds()?;
        let (kind, drill_mm) = match self {
            Self::Through(_) => {
                if top.is_none() || bottom.is_none() {
                    return Err(invalid("FPL through pad requires both copper faces"));
                }
                for face in [bottom, find("IN1")].into_iter().flatten() {
                    if face.shape != copper.shape
                        || !near(
                            f64::from(face.hole_radius_mil),
                            f64::from(copper.hole_radius_mil),
                        )
                    {
                        return Err(invalid("Conflicting FPL copper faces"));
                    }
                }
                ("thru_hole", Some(bore(stack, copper, bounds.center)?))
            }
            Self::Surface(_) => {
                if (top.is_some() && bottom.is_some())
                    || find("IN1").is_some()
                    || find("DRILLT").is_some()
                    || find("DRILLD").is_some()
                    || stack.layers.iter().any(|l| l.hole_radius_mil != 0.0)
                {
                    return Err(invalid("Ambiguous FPL surface pad"));
                }
                ("smd", None)
            }
        };
        Ok(Pad {
            number: stack.number.clone(),
            kind: kind.into(),
            shape: bounds.shape.into(),
            position_mm: std::array::from_fn(|i| {
                (bounds.center[i] - f64::from(origin[i])) * MM_PER_MIL
            }),
            // Orthogonal rotations are already reflected in the two corners.
            // Retain these axes rather than swapping width and height again.
            angle: 0.0,
            size_mm: bounds.size.map(|v| v * MM_PER_MIL),
            drill_mm,
            offset_mm: [0.0; 2],
            corner_radius_mm: None,
            has_shape_overrides: bounds.shape == "custom",
            layers,
        })
    }
}

impl ImportMapper<FootprintRecord, Footprint> for Mapper {
    type Error = io::Error;

    fn to_model(&self, source: &FootprintRecord) -> io::Result<Footprint> {
        let mut model = self.to_model(&source.entry)?;
        if !source.origin_mil.iter().all(|v| v.is_finite()) {
            return Err(invalid("Invalid FPL footprint origin"));
        }
        model.description.clone_from(&source.description);
        model.pads = source
            .pads
            .iter()
            .map(|pad| {
                pad.physical(source.origin_mil).map_err(|e| {
                    io::Error::new(
                        e.kind(),
                        format!(
                            "{} pad record {}: {e}",
                            source.entry.name,
                            pad.stack().index
                        ),
                    )
                })
            })
            .collect::<io::Result<_>>()?;
        Ok(model)
    }
}
