use std::io;
use tiara_artwork::{ApertureShape, Artwork, Point, Primitive, PrimitivePolarity};
use tiara_format_gcode::{ArtworkMapper, Gcode, Setup, Units};
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};

const fn setup() -> Setup {
    Setup {
        units: Units::Millimetres,
        tool_diameter: 0.8,
        clearance_z: 2.5,
        cut_z: -0.2,
        plunge_feed: 30.0,
        cut_feed: 120.0,
        spindle_rpm: 8000,
    }
}

fn drawing() -> io::Result<Artwork> {
    let polarity = PrimitivePolarity::Dark;
    Artwork::from_primitives(vec![
        Primitive::Stroke {
            start: Point {
                x: 1.123_456_789,
                y: -2.0,
            },
            end: Point { x: 25.4, y: 0.0 },
            width: 0.8,
            polarity,
        },
        Primitive::Flash {
            position: Point { x: 0.0, y: 50.8 },
            aperture: ApertureShape::Circle { diameter: 0.8 },
            polarity,
        },
    ])
    .ok_or_else(|| io::Error::other("missing fixture"))
}

#[test]
fn metric_moves_retract_between_operations_and_keep_precision() -> io::Result<()> {
    let art = drawing()?;
    let job = setup().to_record(&art)?;
    let mut bytes = Vec::new();
    Gcode.export(&job, &mut bytes)?;
    let doc = Gcode.import(&bytes)?;
    assert_eq!(
        doc.source(),
        "(TIARA MILL 1 D0.8 F120)\nG21\nG17 G90 G94 G40 G80 G97 G61.1\nG0 Z2.5\nM3 S8000\nG0 X1.123456789 Y-2\nG1 Z-0.2 F30\nG1 X25.4 Y0 F120\nG0 Z2.5\nG0 X0 Y50.8\nG1 Z-0.2 F30\nG0 Z2.5\nM5\nM2\n"
    );
    assert_eq!(ArtworkMapper.to_model(&doc.job()?)?, art);
    for broken in ["G20 G91", "G1 Z-0.1 F1", "M3 S0"] {
        let text = doc.source().replacen("G1 Z-0.2 F30", broken, 1);
        assert!(Gcode.import(text.as_bytes())?.job().is_err());
    }
    Ok(())
}

#[test]
fn imperial_units_use_physical_tool_width() -> io::Result<()> {
    let art = drawing()?;
    let config = Setup {
        units: Units::Inches,
        tool_diameter: 0.8 / 25.4,
        ..setup()
    };
    let job = config.to_record(&art)?;
    let mut bytes = Vec::new();
    Gcode.export(&job, &mut bytes)?;
    let doc = Gcode.import(&bytes)?;
    assert!(doc.source().contains("\nG20\n"));
    assert!(doc.source().contains("G1 X1 Y0 F120"));
    assert!(doc.source().contains("G0 X0 Y2"));
    assert_eq!(doc.job()?, job);
    Ok(())
}

#[test]
fn preserve_other_programs_without_assuming_their_toolpath() -> io::Result<()> {
    let input = b"N10 G90 (absolute)\r\nG2 X2.5 Y5 I1 J2 ;arc\r\nM30\r\n";
    let doc = Gcode.import(input)?;
    assert!(
        doc.program()
            .blocks
            .iter()
            .any(|b| b.line_number == Some(10))
    );
    assert!(doc.job().is_err());
    let mut copy = Vec::new();
    Gcode.export(&doc, &mut copy)?;
    assert_eq!(copy, input);
    assert!(Gcode.import(b"(@comment)").is_err());
    assert!(Gcode.import(b"G0 X\0").is_err());
    Ok(())
}

#[test]
fn reject_lossy_or_ill_formed_jobs_before_writing() -> io::Result<()> {
    let mut artwork = drawing()?;
    for cfg in [
        Setup {
            cut_z: 0.0,
            ..setup()
        },
        Setup {
            tool_diameter: 0.5,
            ..setup()
        },
        Setup {
            clearance_z: -1.0,
            ..setup()
        },
        Setup {
            spindle_rpm: 0,
            ..setup()
        },
    ] {
        assert!(cfg.to_record(&artwork).is_err());
    }
    let mut job = setup().to_record(&artwork)?;
    job.cuts[1].start[0] = f64::NAN;
    let mut bytes = Vec::new();
    assert!(Gcode.export(&job, &mut bytes).is_err());
    assert!(bytes.is_empty());
    for mark in [
        Primitive::Region {
            polarity: PrimitivePolarity::Dark,
            points: vec![],
        },
        Primitive::Flash {
            position: Point::default(),
            aperture: ApertureShape::Circle { diameter: 0.8 },
            polarity: PrimitivePolarity::Clear,
        },
    ] {
        artwork.primitives[0] = mark;
        assert!(setup().to_record(&artwork).is_err());
    }
    Ok(())
}
