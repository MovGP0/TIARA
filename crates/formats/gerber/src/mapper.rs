// SPDX-License-Identifier: MIT
// Portions adapted with the author's permission from Johann Dirry's
// crates/signex-gerber/src/geometry.rs in MovGP0/signex at 27cbe4b36190.
// Copyright (c) 2026 Johann Dirry.
//! Translate a parsed layer into ordered ink primitives. Normalize source
//! units when mapping the native coordinates, arc offsets and apertures.

use super::invalid;
use gerber_parser::{
    GerberDoc,
    gerber_types::{
        Aperture, Command, CoordinateMode, CoordinateOffset, Coordinates, DCode, ExtendedCode,
        FunctionCode, GCode, InterpolationMode, Operation, Polarity, QuadrantMode, Unit,
    },
};
use std::{f64::consts::TAU, io};
use tiara_artwork::{ApertureShape, Artwork, Point, Primitive, PrimitivePolarity};
use tiara_format_ports::ImportMapper;

pub struct ArtworkMapper;

struct GeometryState {
    current: Point,
    scale: f64,
    aperture: Option<i32>,
    interpolation: InterpolationMode,
    polarity: PrimitivePolarity,
    region: Option<Vec<Point>>,
    marks: Vec<Primitive>,
    vertices: usize,
}

impl ImportMapper<GerberDoc, Artwork> for ArtworkMapper {
    type Error = io::Error;

    fn to_model(&self, layer: &GerberDoc) -> io::Result<Artwork> {
        let scale = match layer.units {
            Some(Unit::Millimeters) => 1.0,
            Some(Unit::Inches) => 25.4,
            None => return Err(invalid("Specify Gerber units in millimetres or inches.")),
        };
        if layer.format_specification.is_none() {
            return Err(invalid("Specify a Gerber coordinate format."));
        }
        let mut state = GeometryState {
            current: Point::default(),
            scale,
            aperture: None,
            interpolation: InterpolationMode::Linear,
            polarity: PrimitivePolarity::Dark,
            region: None,
            marks: Vec::new(),
            vertices: 0,
        };
        for result in &layer.commands {
            let command = result
                .as_ref()
                .map_err(|why| invalid(format!("Gerber parser reported {why}")))?;
            state.apply(command, layer)?;
            if state.marks.len() + state.vertices > 200_000
                || state.region.as_ref().is_some_and(|p| p.len() > 200_000)
            {
                return Err(invalid("Gerber layer exceeds the preview geometry limit."));
            }
        }
        if state.region.is_some() {
            return Err(invalid("Unclosed Gerber region."));
        }
        Artwork::from_primitives(state.marks).ok_or_else(|| invalid("No drawable Gerber artwork."))
    }
}

impl GeometryState {
    fn apply(&mut self, command: &Command, layer: &GerberDoc) -> io::Result<()> {
        match command {
            Command::FunctionCode(FunctionCode::DCode(DCode::SelectAperture(code))) => {
                self.aperture = Some(*code);
            }
            Command::FunctionCode(FunctionCode::DCode(DCode::Operation(op))) => {
                self.operation(op, layer)?;
            }
            Command::FunctionCode(FunctionCode::GCode(GCode::InterpolationMode(mode))) => {
                self.interpolation = *mode;
            }
            Command::FunctionCode(FunctionCode::GCode(GCode::QuadrantMode(
                QuadrantMode::Single,
            ))) => return Err(invalid("Single-quadrant Gerber arcs are unsupported.")),
            Command::FunctionCode(FunctionCode::GCode(GCode::RegionMode(true))) => {
                if self.region.is_some() {
                    return Err(invalid("Nested Gerber regions are unsupported."));
                }
                self.region = Some(vec![self.current]);
            }
            Command::FunctionCode(FunctionCode::GCode(GCode::RegionMode(false))) => {
                let points = self
                    .region
                    .take()
                    .ok_or_else(|| invalid("Unexpected end of Gerber region."))?;
                if points.len() < 3 {
                    return Err(invalid("Incomplete Gerber region."));
                }
                self.marks.push(Primitive::Region {
                    points,
                    polarity: self.polarity,
                });
            }
            Command::ExtendedCode(ExtendedCode::LoadPolarity(polarity)) => {
                self.polarity = match polarity {
                    Polarity::Dark => PrimitivePolarity::Dark,
                    Polarity::Clear => PrimitivePolarity::Clear,
                };
            }
            Command::ExtendedCode(
                ExtendedCode::ImageName(_)
                | ExtendedCode::ApertureAttribute(_)
                | ExtendedCode::FileAttribute(_)
                | ExtendedCode::ObjectAttribute(_)
                | ExtendedCode::DeleteAttribute(_)
                | ExtendedCode::ApertureDefinition(_)
                | ExtendedCode::CoordinateFormat(_)
                | ExtendedCode::Unit(_),
            )
            | Command::FunctionCode(_) => {}
            Command::ExtendedCode(_) => {
                return Err(invalid(
                    "Unsupported Gerber transform, block, macro or repeat.",
                ));
            }
        }
        Ok(())
    }

    fn aperture(&self, layer: &GerberDoc) -> io::Result<ApertureShape> {
        let code = self
            .aperture
            .ok_or_else(|| invalid("Select a Gerber aperture before drawing."))?;
        let aperture = layer
            .apertures
            .get(&code)
            .ok_or_else(|| invalid(format!("Undefined Gerber aperture D{code}.")))?;
        match aperture {
            Aperture::Circle(c) if c.hole_diameter.is_none() && c.diameter > 0.0 => {
                Ok(ApertureShape::Circle {
                    diameter: c.diameter * self.scale,
                })
            }
            Aperture::Rectangle(r) if r.hole_diameter.is_none() && r.x > 0.0 && r.y > 0.0 => {
                Ok(ApertureShape::Rectangle {
                    width: r.x * self.scale,
                    height: r.y * self.scale,
                })
            }
            Aperture::Obround(r) if r.hole_diameter.is_none() && r.x > 0.0 && r.y > 0.0 => {
                Ok(ApertureShape::Obround {
                    width: r.x * self.scale,
                    height: r.y * self.scale,
                })
            }
            Aperture::Polygon(p)
                if p.hole_diameter.is_none()
                    && p.diameter > 0.0
                    && (3..=12).contains(&p.vertices) =>
            {
                Ok(ApertureShape::Polygon {
                    diameter: p.diameter * self.scale,
                    vertices: p.vertices,
                    rotation_degrees: p.rotation.unwrap_or_default(),
                })
            }
            _ => Err(invalid(format!(
                "Unsupported Gerber aperture D{code} (macro, hole or invalid dimensions)."
            ))),
        }
    }

    fn operation(&mut self, op: &Operation, layer: &GerberDoc) -> io::Result<()> {
        match op {
            Operation::Move(coordinates) => {
                self.current = resolve_coordinates(coordinates.as_ref(), self.current, self.scale);
                if let Some(points) = &mut self.region {
                    if points.len() > 1 {
                        return Err(invalid("Multi-contour Gerber regions are unsupported."));
                    }
                    points[0] = self.current;
                }
            }
            Operation::Flash(coordinates) => {
                if self.region.is_some() {
                    return Err(invalid("Unexpected flash in Gerber region."));
                }
                self.current = resolve_coordinates(coordinates.as_ref(), self.current, self.scale);
                self.marks.push(Primitive::Flash {
                    position: self.current,
                    aperture: self.aperture(layer)?,
                    polarity: self.polarity,
                });
            }
            Operation::Interpolate(coordinates, offset) => {
                let end = resolve_coordinates(coordinates.as_ref(), self.current, self.scale);
                let points = interpolation_points(
                    self.current,
                    end,
                    offset.as_ref(),
                    self.interpolation,
                    self.scale,
                )?;
                if let Some(region) = &mut self.region {
                    self.vertices += points.len() - 1;
                    region.extend(points.into_iter().skip(1));
                } else {
                    let ApertureShape::Circle { diameter: width } = self.aperture(layer)? else {
                        return Err(invalid(
                            "Only circular Gerber stroke apertures are supported.",
                        ));
                    };
                    for pair in points.windows(2) {
                        self.marks.push(Primitive::Stroke {
                            start: pair[0],
                            end: pair[1],
                            width,
                            polarity: self.polarity,
                        });
                    }
                }
                self.current = end;
            }
        }
        Ok(())
    }
}
fn resolve_coordinates(coordinates: Option<&Coordinates>, current: Point, scale: f64) -> Point {
    let Some(coordinates) = coordinates else {
        return current;
    };
    Point {
        x: resolve_axis(
            coordinates.x.map(|n| f64::from(n) * scale),
            current.x,
            coordinates.format.coordinate_mode,
        ),
        y: resolve_axis(
            coordinates.y.map(|n| f64::from(n) * scale),
            current.y,
            coordinates.format.coordinate_mode,
        ),
    }
}

fn resolve_axis(value: Option<f64>, current: f64, mode: CoordinateMode) -> f64 {
    match (value, mode) {
        (Some(value), CoordinateMode::Absolute) => value,
        (Some(value), CoordinateMode::Incremental) => current + value,
        (None, _) => current,
    }
}

fn interpolation_points(
    start: Point,
    end: Point,
    offset: Option<&CoordinateOffset>,
    mode: InterpolationMode,
    scale: f64,
) -> io::Result<Vec<Point>> {
    if mode == InterpolationMode::Linear {
        return Ok(vec![start, end]);
    }
    let Some(offset) = offset else {
        return Err(invalid("Missing Gerber arc centre or zero radius."));
    };
    let center = Point {
        x: start.x + offset.x.map(|n| f64::from(n) * scale).unwrap_or_default(),
        y: start.y + offset.y.map(|n| f64::from(n) * scale).unwrap_or_default(),
    };
    let radius = (start.x - center.x).hypot(start.y - center.y);
    if radius <= f64::EPSILON {
        return Err(invalid("Missing Gerber arc centre or zero radius."));
    }

    let start_angle = (start.y - center.y).atan2(start.x - center.x);
    let end_angle = (end.y - center.y).atan2(end.x - center.x);
    let clockwise = mode == InterpolationMode::ClockwiseCircular;
    let mut sweep = end_angle - start_angle;
    if clockwise {
        if sweep >= 0.0 {
            sweep -= TAU;
        }
    } else if sweep <= 0.0 {
        sweep += TAU;
    }
    if (end.x - start.x).abs() < 1e-9 && (end.y - start.y).abs() < 1e-9 {
        sweep = if clockwise { -TAU } else { TAU };
    }

    // Approximate arcs for display with at most five degrees per chord.
    let segments = (4_u32..=72)
        .find(|n| f64::from(*n) * TAU / 72.0 >= sweep.abs())
        .unwrap_or(72);
    let mut points = vec![start];
    for index in 1..segments {
        let t = f64::from(index) / f64::from(segments);
        let angle = sweep.mul_add(t, start_angle);
        points.push(Point {
            x: radius.mul_add(angle.cos(), center.x),
            y: radius.mul_add(angle.sin(), center.y),
        });
    }
    points.push(end);
    Ok(points)
}
