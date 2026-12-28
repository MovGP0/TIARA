//! Physical projection of checked pad stacks. Original drawing objects
//! remain in the library, including negative planes and fabrication layers.
use crate::{FootprintRecord, LayerShape, Mapper, PadLayer, PadRecord, PadStack, invalid};
use std::io;
use tiara_format_ports::ImportMapper;
use tiara_parts::{CopperFace, Footprint, Pad};

const MM_PER_MIL: f64 = 0.0254;
// Rectangles store independently rounded f32 corners. At typical library
// coordinates the resulting error is a fraction of a thousandth of a mil.
const EPSILON_MIL: f64 = 0.001;

struct Bounds {
    center: [f64; 2],
    size: [f64; 2],
    shape: &'static str,
}

impl Bounds {
    fn offset_mm(&self, at: [f64; 2]) -> [f64; 2] {
        std::array::from_fn(|i| (self.center[i] - at[i]) * MM_PER_MIL)
    }

    fn face(&self, layer: &str, at: [f64; 2]) -> CopperFace {
        CopperFace {
            layer: layer.to_owned(),
            shape: self.shape.into(),
            corner_radius_mm: None,
            size_mm: self.size.map(|v| v * MM_PER_MIL),
            offset_mm: self.offset_mm(at),
        }
    }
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

struct Bore {
    center: [f64; 2],
    diameter: f64,
}

fn bore(stack: &PadStack) -> io::Result<Bore> {
    // PCB_en.chm, footprint editor Pad and IC Wizard. A through pad has
    // a circular bore, including on a square land. Require agreement with
    // both the drill drawing and drill tape before publishing its diameter.
    let drill = |name| {
        stack
            .layers
            .iter()
            .find(|l| l.name == name)
            .ok_or_else(|| invalid("Missing FPL drill layer"))
    };
    let drawing = drill("DRILLD")?;
    let tape = drill("DRILLT")?;
    let diameter = 2.0 * f64::from(drawing.hole_radius_mil);
    if !diameter.is_finite() || diameter <= 0.0 {
        return Err(invalid("Missing FPL drill diameter"));
    }
    let center = drawing.shape.bounds()?.center;
    for layer in [drawing, tape] {
        let bounds = layer.shape.bounds()?;
        if !near(diameter, 2.0 * f64::from(layer.hole_radius_mil))
            || bounds.shape == "custom"
            || !(0..2).all(|i| near(bounds.center[i], center[i]) && near(bounds.size[i], diameter))
        {
            return Err(invalid("Conflicting FPL bore and drill layer dimensions"));
        }
    }
    Ok(Bore { center, diameter })
}

fn copper_layer(name: &str) -> Option<&'static str> {
    match name {
        "TOP" => Some("F.Cu"),
        "BOTTOM" => Some("B.Cu"),
        "IN1" => Some("In1.Cu"),
        _ => None,
    }
}

impl Bore {
    fn fits(&self, bounds: &Bounds) -> bool {
        let [x, y] = std::array::from_fn(|i| (bounds.center[i] - self.center[i]).abs());
        let [width, height] = bounds.size;
        if bounds.shape == "circle" {
            x.hypot(y).mul_add(2.0, self.diameter) <= width + EPSILON_MIL
        } else {
            // For an unresolved corner style this verifies its envelope only.
            x.mul_add(2.0, self.diameter) <= width + EPSILON_MIL
                && y.mul_add(2.0, self.diameter) <= height + EPSILON_MIL
        }
    }

    fn faces(&self, stack: &PadStack, top: &PadLayer) -> io::Result<Vec<CopperFace>> {
        let mut faces = Vec::new();
        let varying = stack
            .layers
            .iter()
            .any(|layer| copper_layer(&layer.name).is_some() && layer.shape != top.shape);
        for layer in &stack.layers {
            let Some(name) = copper_layer(&layer.name) else {
                continue;
            };
            if layer.hole_radius_mil <= 0.0
                || !near(self.diameter, 2.0 * f64::from(layer.hole_radius_mil))
            {
                return Err(invalid("Conflicting FPL copper bore diameter"));
            }
            let bounds = layer.shape.bounds()?;
            if !self.fits(&bounds) {
                return Err(invalid("FPL bore extends outside a copper face"));
            }
            if varying {
                faces.push(bounds.face(name, self.center));
            }
        }
        Ok(faces)
    }
}

fn layers(stack: &PadStack) -> io::Result<Vec<String>> {
    let mut result = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for layer in &stack.layers {
        if !seen.insert(&layer.name) {
            return Err(invalid("Repeated FPL pad layer"));
        }
        let name = match layer.name.as_str() {
            "SMTOP" => "F.Mask",
            "SMBOTTOM" => "B.Mask",
            "SPTOP" => "F.Paste",
            "SPBOTTOM" => "B.Paste",
            "DRILLD" | "DRILLT" | "GND" | "PWR" | "ADTOP" | "ADBOTTOM" => continue,
            other => copper_layer(other).ok_or_else(|| invalid("Unsupported FPL pad layer"))?,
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
        let (kind, position, drill_mm, copper_faces) = match self {
            Self::Through(_) => {
                if top.is_none() || bottom.is_none() {
                    return Err(invalid("FPL through pad requires both copper faces"));
                }
                let hole = bore(stack)?;
                let faces = hole.faces(stack, copper)?;
                (
                    "thru_hole",
                    hole.center,
                    Some([hole.diameter * MM_PER_MIL; 2]),
                    faces,
                )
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
                ("smd", bounds.center, None, Vec::new())
            }
        };
        Ok(Pad {
            number: stack.number.clone(),
            kind: kind.into(),
            shape: bounds.shape.into(),
            position_mm: std::array::from_fn(|i| (position[i] - f64::from(origin[i])) * MM_PER_MIL),
            // Orthogonal rotations are already reflected in the two corners.
            // Retain these axes rather than swapping width and height again.
            angle: 0.0,
            size_mm: bounds.size.map(|v| v * MM_PER_MIL),
            drill_mm,
            offset_mm: bounds.offset_mm(position),
            corner_radius_mm: None,
            has_shape_overrides: !copper_faces.is_empty() || bounds.shape == "custom",
            copper_faces,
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
