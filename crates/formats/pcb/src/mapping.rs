//! Physical geometry only. Footprint properties, fabrication attributes,
//! 3D models and net assignments remain with their source documents.
use crate::{Contact, Element, Layer, Point, Terminal, Trace, invalid};
use std::io;
use tiara_artwork::{ApertureShape, Artwork, Point as Mm, Primitive, PrimitivePolarity};
use tiara_format_ports::{ExportMapper, ImportMapper};
use tiara_parts::{Footprint, Pad};

const NM: f64 = 1_000_000.0;

// Quantize once at the nanometre boundary, before any pad geometry math.
#[allow(clippy::cast_possible_truncation)]
pub fn nm(mm: f64) -> io::Result<i32> {
    let value = (mm * NM).round();
    if !(f64::from(i32::MIN)..=f64::from(i32::MAX)).contains(&value) {
        return Err(invalid("Invalid PCB distance"));
    }
    Ok(value as i32)
}

fn point(p: [f64; 2]) -> io::Result<Point> {
    Ok(Point {
        x: nm(p[0])?,
        y: nm(p[1])?,
    })
}
fn mm(p: Point) -> Mm {
    Mm {
        x: f64::from(p.x) / NM,
        y: f64::from(p.y) / NM,
    }
}

pub struct Placement {
    pub origin: Point,
    pub reference: String,
    pub value: String,
    /// Full amount added to pad width, in nanometres.
    pub clearance: i32,
    pub mask_expansion: i32,
}

fn pad_ends(at: Point, x: i32, y: i32) -> io::Result<(Point, Point)> {
    let span = x - y;
    if span % 2 != 0 {
        return Err(invalid("PCB pad needs half-nanometre endpoints"));
    }
    let dx = span.max(0) / 2;
    let dy = (-span).max(0) / 2;
    let overflow = || invalid("PCB pad endpoint overflow");
    Ok((
        Point {
            x: at.x.checked_sub(dx).ok_or_else(overflow)?,
            y: at.y.checked_sub(dy).ok_or_else(overflow)?,
        },
        Point {
            x: at.x.checked_add(dx).ok_or_else(overflow)?,
            y: at.y.checked_add(dy).ok_or_else(overflow)?,
        },
    ))
}

impl Placement {
    fn terminal(&self, pad: &Pad) -> io::Result<Terminal> {
        if pad.has_shape_overrides
            || !matches!(pad.offset_mm, [0.0, 0.0])
            || !matches!(pad.corner_radius_mm, None | Some(0.0))
        {
            return Err(invalid(
                "PCB output requires a centred pad without corner rounding or custom contours",
            ));
        }
        let at = point(pad.position_mm)?;
        let (mut x, mut y) = (nm(pad.size_mm[0])?, nm(pad.size_mm[1])?);
        if x <= 0 || y <= 0 || pad.number.trim().is_empty() {
            return Err(invalid("Invalid PCB pad"));
        }
        let square = match pad.shape.as_str() {
            "circle" if x == y => false,
            "oval" => false,
            "rect" => true,
            _ => return Err(invalid("Unsupported PCB pad shape")),
        };
        match pad.angle.rem_euclid(180.0) {
            0.0 => {}
            90.0 => std::mem::swap(&mut x, &mut y),
            angle if angle.is_finite() && !square && x == y => {}
            _ => return Err(invalid("PCB pad requires a quarter turn")),
        }
        let width = x.min(y);
        let has = |layer: &str| pad.layers.iter().any(|name| name == layer);
        let geometry = match (pad.kind.as_str(), pad.drill_mm) {
            ("thru_hole", Some([a, b])) if x == y && has("*.Cu") => {
                let drill = nm(a)?;
                if nm(b)? != drill || drill <= 0 || drill >= width {
                    return Err(invalid("Expected a circular PCB drill inside copper"));
                }
                Contact::Pin { at, drill }
            }
            ("smd", None) if has("F.Cu") != has("B.Cu") && !has("*.Cu") => {
                let (from, to) = pad_ends(at, x, y)?;
                Contact::Pad {
                    from,
                    to,
                    solder: has("B.Cu"),
                }
            }
            _ => return Err(invalid("Unsupported PCB pad stack")),
        };
        let mask = width
            .checked_add(self.mask_expansion)
            .filter(|m| *m >= 0)
            .ok_or_else(|| invalid("Invalid solder mask expansion"))?;
        Ok(Terminal {
            number: pad.number.clone(),
            name: String::new(),
            geometry,
            width,
            clearance: self.clearance,
            mask,
            square,
        })
    }
}

impl ExportMapper<Footprint, Element> for Placement {
    type Error = io::Error;
    fn to_record(&self, footprint: &Footprint) -> io::Result<Element> {
        let solder = match footprint.layer.as_str() {
            "F.Cu" => false,
            "B.Cu" => true,
            _ => return Err(invalid("Expected a top or bottom footprint")),
        };
        if footprint.pads.is_empty() || self.reference.trim().is_empty() || self.clearance < 0 {
            return Err(invalid("Invalid PCB placement"));
        }
        Ok(Element {
            description: footprint.name.clone(),
            reference: self.reference.clone(),
            value: self.value.clone(),
            origin: self.origin,
            solder,
            terminals: footprint
                .pads
                .iter()
                .map(|pad| self.terminal(pad))
                .collect::<io::Result<_>>()?,
        })
    }
}

#[derive(Default)]
pub struct Copper {
    /// Full amount added to trace width, in nanometres.
    pub clearance: i32,
}

impl ExportMapper<Artwork, Layer> for Copper {
    type Error = io::Error;
    fn to_record(&self, art: &Artwork) -> io::Result<Layer> {
        if self.clearance < 0 {
            return Err(invalid("Negative PCB clearance"));
        }
        let mut layer = Layer::default();
        let loc = |p: Mm| point([p.x, p.y]);
        for item in &art.primitives {
            let (a, b, w) = match item {
                Primitive::Stroke {
                    start,
                    end,
                    width,
                    polarity: PrimitivePolarity::Dark,
                } => (*start, *end, *width),
                Primitive::Flash {
                    position,
                    aperture: ApertureShape::Circle { diameter },
                    polarity: PrimitivePolarity::Dark,
                } => (*position, *position, *diameter),
                Primitive::Region {
                    points,
                    polarity: PrimitivePolarity::Dark,
                } if points.len() >= 3 => {
                    layer
                        .polygons
                        .push(points.iter().copied().map(loc).collect::<io::Result<_>>()?);
                    continue;
                }
                _ => {
                    return Err(invalid(
                        "PCB copper needs positive strokes, disks or regions",
                    ));
                }
            };
            let width = nm(w)?;
            if width <= 0 {
                return Err(invalid("Invalid copper width"));
            }
            layer.traces.push(Trace {
                start: loc(a)?,
                end: loc(b)?,
                width,
                clearance: self.clearance,
            });
        }
        Ok(layer)
    }
}

impl ImportMapper<Layer, Artwork> for Copper {
    type Error = io::Error;
    fn to_model(&self, layer: &Layer) -> io::Result<Artwork> {
        let mut primitives = Vec::new();
        let polarity = PrimitivePolarity::Dark;
        for t in &layer.traces {
            if t.width <= 0 {
                return Err(invalid("Invalid copper width"));
            }
            let width = f64::from(t.width) / NM;
            if t.start == t.end {
                primitives.push(Primitive::Flash {
                    position: mm(t.start),
                    aperture: ApertureShape::Circle { diameter: width },
                    polarity,
                });
            } else {
                primitives.push(Primitive::Stroke {
                    start: mm(t.start),
                    end: mm(t.end),
                    width,
                    polarity,
                });
            }
        }
        for poly in &layer.polygons {
            if poly.len() < 3 {
                return Err(invalid("Invalid copper region"));
            }
            primitives.push(Primitive::Region {
                points: poly.iter().copied().map(mm).collect(),
                polarity,
            });
        }
        Artwork::from_primitives(primitives).ok_or_else(|| invalid("Empty PCB copper layer"))
    }
}
/// Read the pad geometry relative to the element mark. Placement,
/// clearance and mask settings remain on the external element.
pub struct Geometry;

impl ImportMapper<Element, Footprint> for Geometry {
    type Error = io::Error;
    fn to_model(&self, element: &Element) -> io::Result<Footprint> {
        let mut pads = Vec::new();
        for t in &element.terminals {
            if t.width <= 0 {
                return Err(invalid("Invalid PCB pad width"));
            }
            let w = f64::from(t.width) / NM;
            let (kind, position_mm, size_mm, drill_mm, layers) = match t.geometry {
                Contact::Pin { at, drill } => {
                    if drill <= 0 || drill >= t.width {
                        return Err(invalid("Invalid PCB pin drill"));
                    }
                    let pos = mm(at);
                    (
                        "thru_hole",
                        [pos.x, pos.y],
                        [w, w],
                        Some([f64::from(drill) / NM; 2]),
                        vec!["*.Cu".into(), "*.Mask".into()],
                    )
                }
                Contact::Pad { from, to, solder } => {
                    if from.x != to.x && from.y != to.y {
                        return Err(invalid("Diagonal PCB pad cannot be projected"));
                    }
                    let (a, b) = (mm(from), mm(to));
                    let side = if solder { "B" } else { "F" };
                    (
                        "smd",
                        [a.x.midpoint(b.x), a.y.midpoint(b.y)],
                        [w + (a.x - b.x).abs(), w + (a.y - b.y).abs()],
                        None,
                        vec![format!("{side}.Cu"), format!("{side}.Mask")],
                    )
                }
            };
            let shape = if t.square {
                "rect"
            } else if matches!(t.geometry, Contact::Pin { .. })
                || matches!(t.geometry,Contact::Pad{from,to,..} if from==to)
            {
                "circle"
            } else {
                "oval"
            };
            pads.push(Pad {
                number: t.number.clone(),
                kind: kind.into(),
                shape: shape.into(),
                position_mm,
                angle: 0.0,
                size_mm,
                drill_mm,
                offset_mm: [0.0; 2],
                corner_radius_mm: None,
                has_shape_overrides: false,
                copper_faces: Vec::new(),
                layers,
            });
        }
        Ok(Footprint {
            name: element.description.clone(),
            description: String::new(),
            tags: String::new(),
            layer: if element.solder { "B.Cu" } else { "F.Cu" }.into(),
            fields: vec![],
            pads,
            models: vec![],
        })
    }
}
