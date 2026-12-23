//! Export tests for TIARA-8a4.36.55. Expected records and text are written
//! out by hand from the RS-274X rules, not captured from a first run.

use super::*;
use tiara_artwork::{ApertureShape, Point, Primitive, PrimitivePolarity};
use tiara_format_ports::{Export, ExportMapper};

const fn p(x: f64, y: f64) -> Point {
    Point { x, y }
}

fn sample(region: Vec<Point>) -> Artwork {
    Artwork::from_primitives(vec![
        Primitive::Stroke {
            start: p(0.0, 0.0),
            end: p(1.5, -2.25),
            width: 0.2,
            polarity: PrimitivePolarity::Dark,
        },
        Primitive::Flash {
            position: p(-3.0, 4.0),
            aperture: ApertureShape::Rectangle {
                width: 1.0,
                height: 0.5,
            },
            polarity: PrimitivePolarity::Clear,
        },
        Primitive::Flash {
            position: p(2.0, 2.0),
            aperture: ApertureShape::Polygon {
                diameter: 1.0,
                vertices: 6,
                rotation_degrees: 15.0,
            },
            polarity: PrimitivePolarity::Clear,
        },
        Primitive::Region {
            points: region,
            polarity: PrimitivePolarity::Dark,
        },
        Primitive::Stroke {
            start: p(1.5, -2.25),
            end: p(-1.0, -1.0),
            width: 0.2,
            polarity: PrimitivePolarity::Dark,
        },
    ])
    .unwrap()
}

fn open_triangle() -> Vec<Point> {
    vec![p(0.0, 0.0), p(1.0, 0.0), p(0.0, 1.0)]
}

fn closed_triangle() -> Vec<Point> {
    vec![p(0.0, 0.0), p(1.0, 0.0), p(0.0, 1.0), p(0.0, 0.0)]
}

fn export(artwork: &Artwork) -> io::Result<String> {
    let mut bytes = Vec::new();
    Gerber.export(artwork, &mut bytes)?;
    utf8(bytes)
}

fn utf8(bytes: Vec<u8>) -> io::Result<String> {
    String::from_utf8(bytes).map_err(|_| invalid("utf-8"))
}

const fn at(x: i64, y: i64) -> Coordinate {
    Coordinate { x, y }
}

#[test]
fn mapper_builds_ordered_records_in_nanometres() -> io::Result<()> {
    let layer = RecordMapper.to_record(&sample(open_triangle()))?;
    assert_eq!(
        layer.apertures,
        [
            ApertureDefinition {
                code: 10,
                template: Template::Circle { diameter: 200_000 },
            },
            ApertureDefinition {
                code: 11,
                template: Template::Rectangle {
                    x: 1_000_000,
                    y: 500_000,
                },
            },
            ApertureDefinition {
                code: 12,
                template: Template::Polygon {
                    diameter: 1_000_000,
                    vertices: 6,
                    microdegrees: 15_000_000,
                },
            },
        ]
    );
    assert_eq!(
        layer.statements,
        [
            Statement::SelectAperture(10),
            Statement::Move(at(0, 0)),
            Statement::Interpolate(at(1_500_000, -2_250_000)),
            Statement::LoadPolarity { clear: true },
            Statement::SelectAperture(11),
            Statement::Flash(at(-3_000_000, 4_000_000)),
            Statement::SelectAperture(12),
            Statement::Flash(at(2_000_000, 2_000_000)),
            Statement::LoadPolarity { clear: false },
            Statement::RegionStart,
            Statement::Move(at(0, 0)),
            Statement::Interpolate(at(1_000_000, 0)),
            Statement::Interpolate(at(0, 1_000_000)),
            Statement::Interpolate(at(0, 0)),
            Statement::RegionEnd,
            // D10 is reused; the pen is not at the stroke start, so it moves.
            Statement::SelectAperture(10),
            Statement::Move(at(1_500_000, -2_250_000)),
            Statement::Interpolate(at(-1_000_000, -1_000_000)),
        ]
    );
    Ok(())
}

#[test]
fn encoder_writes_exact_rs274x_text() -> io::Result<()> {
    let expected = "%FSLAX46Y46*%\n%MOMM*%\n\
        %ADD10C,0.2*%\n%ADD11R,1X0.5*%\n%ADD12P,1X6X15*%\nG01*\n\
        D10*\nX0Y0D02*\nX1500000Y-2250000D01*\n\
        %LPC*%\nD11*\nX-3000000Y4000000D03*\nD12*\nX2000000Y2000000D03*\n\
        %LPD*%\nG36*\nX0Y0D02*\nX1000000Y0D01*\nX0Y1000000D01*\nX0Y0D01*\nG37*\n\
        D10*\nX1500000Y-2250000D02*\nX-1000000Y-1000000D01*\nM02*\n";
    assert_eq!(export(&sample(closed_triangle()))?, expected);
    Ok(())
}

#[test]
fn decimals_keep_sign_and_drop_trailing_zeros() -> io::Result<()> {
    let layer = Layer {
        apertures: vec![
            ApertureDefinition {
                code: 10,
                template: Template::Obround {
                    x: 1,
                    y: 12_345_678,
                },
            },
            ApertureDefinition {
                code: 11,
                template: Template::Polygon {
                    diameter: 2_000_000,
                    vertices: 3,
                    microdegrees: -45_500_000,
                },
            },
        ],
        statements: vec![],
    };
    let text = utf8(encode(&layer)?)?;
    assert!(text.contains("%ADD10O,0.000001X12.345678*%\n"), "{text}");
    assert!(text.contains("%ADD11P,2X3X-45.5*%\n"), "{text}");
    Ok(())
}

#[test]
fn import_export_roundtrip_preserves_primitives() -> io::Result<()> {
    let original = sample(closed_triangle());
    let text = export(&original)?;
    let restored = Gerber.import(text.as_bytes())?;
    assert_eq!(restored, original);
    // A second pass writes the identical file.
    assert_eq!(export(&restored)?, text);
    Ok(())
}

#[test]
fn lossy_conversions_are_quantized_and_closed() -> io::Result<()> {
    let artwork = Artwork::from_primitives(vec![
        Primitive::Flash {
            position: p(1.000_000_4, -0.000_000_6),
            aperture: ApertureShape::Circle {
                diameter: 0.300_000_49,
            },
            polarity: PrimitivePolarity::Dark,
        },
        Primitive::Region {
            points: open_triangle(),
            polarity: PrimitivePolarity::Clear,
        },
    ])
    .unwrap();
    let restored = Gerber.import(export(&artwork)?.as_bytes())?;
    let expected = Artwork::from_primitives(vec![
        Primitive::Flash {
            position: p(1.0, -0.000_001),
            aperture: ApertureShape::Circle { diameter: 0.3 },
            polarity: PrimitivePolarity::Dark,
        },
        Primitive::Region {
            points: closed_triangle(),
            polarity: PrimitivePolarity::Clear,
        },
    ])
    .unwrap();
    assert_eq!(restored, expected);
    Ok(())
}

#[test]
fn unrepresentable_or_degenerate_artwork_writes_nothing() {
    let stroke = |start: Point, width: f64| Primitive::Stroke {
        start,
        end: p(0.0, 0.0),
        width,
        polarity: PrimitivePolarity::Dark,
    };
    let flash = |aperture: ApertureShape| Primitive::Flash {
        position: p(0.0, 0.0),
        aperture,
        polarity: PrimitivePolarity::Dark,
    };
    let region = |points: Vec<Point>| Primitive::Region {
        points,
        polarity: PrimitivePolarity::Dark,
    };
    let polygon = |vertices: u8, rotation_degrees: f64| {
        flash(ApertureShape::Polygon {
            diameter: 1.0,
            vertices,
            rotation_degrees,
        })
    };
    let cases = [
        vec![],
        vec![stroke(p(f64::NAN, 0.0), 0.1)],
        vec![stroke(p(0.0, f64::INFINITY), 0.1)],
        vec![stroke(p(10_000.0, 0.0), 0.1)],
        vec![stroke(p(0.0, -10_000.0), 0.1)],
        vec![stroke(p(1.0, 0.0), 0.0)],
        vec![stroke(p(1.0, 0.0), 0.000_000_4)],
        vec![stroke(p(1.0, 0.0), -0.1)],
        vec![flash(ApertureShape::Rectangle {
            width: 1.0,
            height: 0.0,
        })],
        vec![flash(ApertureShape::Obround {
            width: f64::NAN,
            height: 1.0,
        })],
        vec![polygon(2, 0.0)],
        vec![polygon(13, 0.0)],
        vec![polygon(6, 360.5)],
        vec![region(vec![p(0.0, 0.0), p(1.0, 1.0)])],
        vec![region(vec![p(0.0, 0.0), p(1.0, 1.0), p(2.0, 2.0)])],
        // A valid flash before a bad one must not leak into the output.
        vec![
            flash(ApertureShape::Circle { diameter: 1.0 }),
            polygon(1, 0.0),
        ],
    ];
    for primitives in cases {
        let artwork = Artwork {
            primitives,
            bounds: tiara_artwork::Bounds::default(),
        };
        let mut output = Vec::new();
        assert!(Gerber.export(&artwork, &mut output).is_err(), "{artwork:?}");
        assert!(output.is_empty());
    }
}

#[test]
fn geometry_and_output_limits_are_enforced() {
    let stroke = Primitive::Stroke {
        start: p(0.0, 0.0),
        end: p(1.0, 0.0),
        width: 0.1,
        polarity: PrimitivePolarity::Dark,
    };
    let too_many = Artwork {
        primitives: vec![stroke; MAX_ITEMS + 1],
        bounds: tiara_artwork::Bounds::default(),
    };
    assert!(RecordMapper.to_record(&too_many).is_err());

    let point = Statement::Interpolate(at(-9_999_999_999, -9_999_999_999));
    let huge = Layer {
        apertures: vec![],
        statements: vec![point; MAX_BYTES / 20],
    };
    assert!(encode(&huge).is_err());
}

#[test]
fn coordinate_range_edges_are_written() -> io::Result<()> {
    let artwork = Artwork::from_primitives(vec![Primitive::Flash {
        position: p(-9_999.999_999, 9_999.999_999),
        aperture: ApertureShape::Circle { diameter: 0.5 },
        polarity: PrimitivePolarity::Dark,
    }])
    .unwrap();
    let text = export(&artwork)?;
    assert!(text.contains("X-9999999999Y9999999999D03*\n"), "{text}");
    Ok(())
}
