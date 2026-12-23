//! Only map explicitly selected, single-cutter removal artwork. In particular,
//! never reinterpret a copper pour, clear aperture or region as a toolpath.
use super::{Cut, Job, Setup, invalid};
use std::io;
use tiara_artwork::{ApertureShape, Artwork, Point, Primitive, PrimitivePolarity};
use tiara_format_ports::{ExportMapper, ImportMapper};

impl ExportMapper<Artwork, Job> for Setup {
    type Error = io::Error;
    fn to_record(&self, art: &Artwork) -> io::Result<Job> {
        let scale = self.units.mm();
        let coords = |p: Point| [p.x / scale, p.y / scale];
        let mut cuts = Vec::new();
        for mark in &art.primitives {
            let (start, end, width) = match *mark {
                Primitive::Stroke {
                    start,
                    end,
                    width,
                    polarity: PrimitivePolarity::Dark,
                } => (start, Some(end), width),
                Primitive::Flash {
                    position,
                    aperture: ApertureShape::Circle { diameter },
                    polarity: PrimitivePolarity::Dark,
                } => (position, None, diameter),
                _ => {
                    return Err(invalid(
                        "Expected dark centreline strokes and round drill hits",
                    ));
                }
            };
            if !width.is_finite()
                || width <= 0.0
                || self.tool_diameter.mul_add(-scale, width).abs() > 1e-9
            {
                return Err(invalid(
                    "Artwork width differs from selected cutter diameter",
                ));
            }
            cuts.push(Cut {
                start: coords(start),
                end: end.map(coords),
            });
        }
        let job = Job { setup: *self, cuts };
        job.validate()?;
        Ok(job)
    }
}

pub struct ArtworkMapper;
impl ImportMapper<Job, Artwork> for ArtworkMapper {
    type Error = io::Error;
    fn to_model(&self, job: &Job) -> io::Result<Artwork> {
        job.validate()?;
        let mm = job.setup.units.mm();
        let coords = |[x, y]: [f64; 2]| Point {
            x: x * mm,
            y: y * mm,
        };
        let width = job.setup.tool_diameter * mm;
        let polarity = PrimitivePolarity::Dark;
        let marks = job
            .cuts
            .iter()
            .map(|cut| {
                cut.end.map_or_else(
                    || Primitive::Flash {
                        position: coords(cut.start),
                        aperture: ApertureShape::Circle { diameter: width },
                        polarity,
                    },
                    |end| Primitive::Stroke {
                        start: coords(cut.start),
                        end: coords(end),
                        width,
                        polarity,
                    },
                )
            })
            .collect();
        Artwork::from_primitives(marks).ok_or_else(|| invalid("No cutter marks"))
    }
}
