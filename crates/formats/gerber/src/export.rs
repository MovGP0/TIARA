//! Map TIARA artwork to RS-274X output records (TIARA-8a4.36.55).
//!
//! Quantization: millimetre lengths and positions are rounded to the nearest
//! nanometre. Polygon rotations are rounded to the nearest microdegree.
//! Positions must stay within ±9999.999999 mm. Open region contours get a
//! closing segment back to their first vertex. `Artwork::bounds` is derived
//! data and is not written. Standard apertures are shared by equal
//! quantized templates and numbered from D10 in order of first use.

use super::{
    Gerber, invalid,
    output::{ApertureDefinition, Coordinate, Layer, Statement, Template, encode},
};
use std::{collections::HashMap, io};
use tiara_artwork::{ApertureShape, Artwork, Point, Primitive, PrimitivePolarity};
use tiara_format_ports::{Export, ExportMapper};

/// Primitives plus region vertices, matching the reader's geometry limit.
pub const MAX_ITEMS: usize = 200_000;

/// Builds records for one layer. Validation completes before any output.
pub struct RecordMapper;

struct Builder {
    layer: Layer,
    codes: HashMap<Template, u32>,
    selected: Option<u32>,
    polarity: PrimitivePolarity,
    current: Option<Coordinate>,
}

impl ExportMapper<Artwork, Layer> for RecordMapper {
    type Error = io::Error;

    fn to_record(&self, artwork: &Artwork) -> io::Result<Layer> {
        if artwork.primitives.is_empty() {
            return Err(invalid("No drawable artwork to export."));
        }
        let mut items = 0_usize;
        let mut builder = Builder {
            layer: Layer {
                apertures: Vec::new(),
                statements: Vec::new(),
            },
            codes: HashMap::new(),
            selected: None,
            polarity: PrimitivePolarity::Dark,
            current: None,
        };
        for primitive in &artwork.primitives {
            items = items.saturating_add(match primitive {
                Primitive::Region { points, .. } => points.len().saturating_add(1),
                _ => 1,
            });
            if items > MAX_ITEMS {
                return Err(invalid("Artwork exceeds the Gerber export geometry limit."));
            }
            builder.primitive(primitive)?;
        }
        Ok(builder.layer)
    }
}

impl Export<Artwork> for Gerber {
    type Error = io::Error;

    fn export(&self, artwork: &Artwork, output: &mut dyn io::Write) -> io::Result<()> {
        let bytes = encode(&RecordMapper.to_record(artwork)?)?;
        output.write_all(&bytes)
    }
}

impl Builder {
    fn primitive(&mut self, primitive: &Primitive) -> io::Result<()> {
        match primitive {
            Primitive::Stroke {
                start,
                end,
                width,
                polarity,
            } => {
                let template = Template::Circle {
                    diameter: size(*width, "stroke width")?,
                };
                let (start, end) = (coordinate(*start)?, coordinate(*end)?);
                self.set_polarity(*polarity);
                self.select(template)?;
                if self.current != Some(start) {
                    self.push(Statement::Move(start));
                }
                self.push(Statement::Interpolate(end));
                self.current = Some(end);
            }
            Primitive::Flash {
                position,
                aperture,
                polarity,
            } => {
                let (shape, position) = (template(aperture)?, coordinate(*position)?);
                self.set_polarity(*polarity);
                self.select(shape)?;
                self.push(Statement::Flash(position));
                self.current = Some(position);
            }
            Primitive::Region { points, polarity } => {
                let contour = points
                    .iter()
                    .map(|p| coordinate(*p))
                    .collect::<io::Result<Vec<_>>>()?;
                let degenerate = || invalid("Gerber regions need three vertices and an area.");
                if contour.len() < 3 || twice_area(&contour) == 0 {
                    return Err(degenerate());
                }
                let (&first, rest) = contour.split_first().ok_or_else(degenerate)?;
                self.set_polarity(*polarity);
                self.push(Statement::RegionStart);
                self.push(Statement::Move(first));
                for &vertex in rest {
                    self.push(Statement::Interpolate(vertex));
                }
                if rest.last() != Some(&first) {
                    self.push(Statement::Interpolate(first));
                }
                self.push(Statement::RegionEnd);
                self.current = Some(first);
            }
        }
        Ok(())
    }

    fn push(&mut self, statement: Statement) {
        self.layer.statements.push(statement);
    }

    fn set_polarity(&mut self, polarity: PrimitivePolarity) {
        if self.polarity != polarity {
            self.polarity = polarity;
            self.push(Statement::LoadPolarity {
                clear: polarity == PrimitivePolarity::Clear,
            });
        }
    }

    fn select(&mut self, template: Template) -> io::Result<()> {
        let next = u32::try_from(self.layer.apertures.len())
            .ok()
            .and_then(|n| n.checked_add(10))
            .ok_or_else(|| invalid("Too many Gerber apertures."))?;
        let apertures = &mut self.layer.apertures;
        let code = *self.codes.entry(template).or_insert_with(|| {
            apertures.push(ApertureDefinition {
                code: next,
                template,
            });
            next
        });
        if self.selected != Some(code) {
            self.selected = Some(code);
            self.push(Statement::SelectAperture(code));
        }
        Ok(())
    }
}

/// Rounds to whole units of `1 / factor` within `limit`.
fn quantize(value: f64, factor: f64, limit: f64, what: &str) -> io::Result<i64> {
    let scaled = (value * factor).round();
    if !scaled.is_finite() || scaled.abs() > limit {
        return Err(invalid(format!(
            "Gerber {what} {value} is not finite or outside the output range."
        )));
    }
    #[expect(
        clippy::cast_possible_truncation,
        reason = "finite, integral and bounded far below i64::MAX"
    )]
    let units = scaled as i64;
    Ok(units)
}

/// Four integer and six decimal digits of `%FSLAX46Y46*%` in millimetres.
fn nanometres(value: f64, what: &str) -> io::Result<i64> {
    quantize(value, 1e6, 9_999_999_999.0, what)
}

fn size(value: f64, what: &str) -> io::Result<i64> {
    let nm = nanometres(value, what)?;
    if nm <= 0 {
        return Err(invalid(format!(
            "Gerber {what} {value} mm is smaller than the one nanometre resolution."
        )));
    }
    Ok(nm)
}

fn coordinate(point: Point) -> io::Result<Coordinate> {
    Ok(Coordinate {
        x: nanometres(point.x, "X coordinate")?,
        y: nanometres(point.y, "Y coordinate")?,
    })
}

fn template(shape: &ApertureShape) -> io::Result<Template> {
    Ok(match *shape {
        ApertureShape::Circle { diameter } => Template::Circle {
            diameter: size(diameter, "circle diameter")?,
        },
        ApertureShape::Rectangle { width, height } => Template::Rectangle {
            x: size(width, "rectangle width")?,
            y: size(height, "rectangle height")?,
        },
        ApertureShape::Obround { width, height } => Template::Obround {
            x: size(width, "obround width")?,
            y: size(height, "obround height")?,
        },
        ApertureShape::Polygon {
            diameter,
            vertices,
            rotation_degrees,
        } => {
            if !(3..=12).contains(&vertices) {
                return Err(invalid(format!(
                    "Gerber polygons need 3 to 12 vertices, not {vertices}."
                )));
            }
            Template::Polygon {
                diameter: size(diameter, "polygon diameter")?,
                vertices,
                microdegrees: quantize(rotation_degrees, 1e6, 360_000_000.0, "polygon rotation")?,
            }
        }
    })
}

/// Shoelace sum in exact integer arithmetic.
fn twice_area(contour: &[Coordinate]) -> i128 {
    contour
        .iter()
        .zip(contour.iter().cycle().skip(1))
        .map(|(a, b)| i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y))
        .sum()
}
