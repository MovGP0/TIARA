use super::mapper::ArtworkMapper;
use super::record::{EndCode, HeaderEnd, ProgramEnd, Statement};
use super::*;
use tiara_artwork::{ApertureShape, Point, Primitive, PrimitivePolarity};

fn read(source: &str) -> Result<Artwork, ExcellonError> {
    Excellon.import(source.as_bytes())
}

/// A metric decimal file with one 0.5 mm tool selected on line 5.
fn decimal(body: &str) -> Result<Artwork, ExcellonError> {
    read(&format!("M48\nMETRIC\nT1C0.500\n%\nT1\n{body}\nM30\n"))
}

/// The format comment that `KiCad` writes, built without a literal brace pair.
fn kicad_format(spec: &str, zeros: &str) -> String {
    format!("; FORMAT={{{spec}/ absolute / metric / {zeros}}}")
}

fn close(actual: f64, expected: f64) -> bool {
    (actual - expected).abs() < 1e-9
}

fn at(point: Point, x: f64, y: f64) -> bool {
    close(point.x, x) && close(point.y, y)
}

/// Positions and diameters of every flash, in order.
fn flashes(artwork: &Artwork) -> Vec<(Point, f64)> {
    artwork
        .primitives
        .iter()
        .filter_map(|mark| match mark {
            Primitive::Flash {
                position,
                aperture: ApertureShape::Circle { diameter },
                polarity: PrimitivePolarity::Dark,
            } => Some((*position, *diameter)),
            _ => None,
        })
        .collect()
}

#[test]
fn kicad_decimal_fixture_maps_hits_and_slots_in_order() -> Result<(), ExcellonError> {
    let format_line = kicad_format("-:-", "decimal");
    let source = [
        "M48",
        "; DRILL file (KiCad 7.0.0) date 2026-12-23",
        format_line.as_str(),
        "; #@! TF.FileFunction,Plated,1,2,PTH",
        "FMAT,2",
        "METRIC",
        "; #@! TA.AperFunction,Plated,PTH,ComponentDrill",
        "T1C0.800",
        "T2C1.000",
        "%",
        "G90",
        "G05",
        "T1",
        "X101.6Y-50.8",
        "X104.14",
        "Y-53.34",
        "T2",
        "X110.0Y-50.0G85X112.0Y-50.0",
        "T0",
        "M30",
    ]
    .join("\r\n");
    let artwork = read(&source)?;
    let [
        Primitive::Flash {
            position: first,
            aperture: ApertureShape::Circle { diameter },
            polarity: PrimitivePolarity::Dark,
        },
        Primitive::Flash {
            position: second, ..
        },
        Primitive::Flash {
            position: third, ..
        },
        Primitive::Stroke {
            start,
            end,
            width,
            polarity: PrimitivePolarity::Dark,
        },
    ] = artwork.primitives.as_slice()
    else {
        panic!("{artwork:?}");
    };
    assert!(close(*diameter, 0.8) && close(*width, 1.0), "{artwork:?}");
    assert!(at(*first, 101.6, -50.8), "{first:?}");
    assert!(at(*second, 104.14, -50.8), "modal Y kept: {second:?}");
    assert!(at(*third, 104.14, -53.34), "modal X kept: {third:?}");
    assert!(at(*start, 110.0, -50.0) && at(*end, 112.0, -50.0));
    assert!(at(artwork.bounds.min, 101.6 - 0.4, -53.34 - 0.4));
    assert!(at(artwork.bounds.max, 112.0 + 0.5, -50.0 + 0.5));
    Ok(())
}

#[test]
fn altium_style_inch_leading_zero_coordinates_scale_to_millimetres() -> Result<(), ExcellonError> {
    let source = "M48\n;Layer_Color=9474304\n;FILE_FORMAT=2:5\nINCH,LZ\n;TYPE=PLATED\n\
                  T1F00S00C0.0280\n%\nT01\nX009154Y015413\nY-015413\nM30\n";
    let artwork = read(source)?;
    let marks = flashes(&artwork);
    let [(first, diameter), (second, _)] = marks.as_slice() else {
        panic!("{artwork:?}");
    };
    // 2:5 with leading zeros kept: 009154 is 00.91540 inch.
    assert!(at(*first, 0.9154 * 25.4, 1.5413 * 25.4), "{first:?}");
    assert!(at(*second, 0.9154 * 25.4, -1.5413 * 25.4), "{second:?}");
    assert!(close(*diameter, 0.028 * 25.4));
    Ok(())
}

#[test]
fn trailing_zero_pattern_and_kicad_fixed_comment_set_the_digit_format() -> Result<(), ExcellonError>
{
    let trailing = read("M48\nMETRIC,TZ,000.000\nT1C0.300\n%\nT1\nX12345Y-500\nM30\n")?;
    // 3:3 with trailing zeros kept: 12345 is 012.345 and -500 is -000.500.
    assert!(at(flashes(&trailing)[0].0, 12.345, -0.5), "{trailing:?}");

    let kicad = format!(
        "M48\n{}\nFMAT,2\nMETRIC,LZ\nT1C0.800\n%\nT1\nX0123Y-0045\nM30\n",
        kicad_format("3:3", "suppress trailing zeros")
    );
    let leading = read(&kicad)?;
    // 3:3 with leading zeros kept: 0123 is 012.300 and -0045 is -004.500.
    assert!(at(flashes(&leading)[0].0, 12.3, -4.5), "{leading:?}");
    Ok(())
}

#[test]
fn decimal_units_may_change_and_zero_needs_no_format() -> Result<(), ExcellonError> {
    let artwork = decimal("X0Y0\nX1.0Y1.0\nM72\nX1.0\nM71")?;
    let marks = flashes(&artwork);
    assert_eq!(marks.len(), 3, "{artwork:?}");
    assert!(at(marks[0].0, 0.0, 0.0));
    assert!(at(marks[1].0, 1.0, 1.0));
    assert!(at(marks[2].0, 25.4, 1.0), "{:?}", marks[2]);
    Ok(())
}

#[test]
fn undeclared_or_conflicting_scaling_is_refused() {
    let cases = [
        // A fixed coordinate without a digit format.
        ("M48\nMETRIC,TZ\nT1C0.5\n%\nT1\nX1000Y1000\nM30", 6),
        // A fixed coordinate without a zero mode.
        (
            "M48\n;FILE_FORMAT=3:3\nMETRIC\nT1C0.5\n%\nT1\nX1000Y1000\nM30",
            7,
        ),
        // A tool before any units.
        ("M48\nT1C0.5\n%\nT1\nX1.0Y1.0\nM30", 2),
        // Two digit formats.
        (
            "M48\n;FILE_FORMAT=3:3\nMETRIC,TZ,00.0000\nT1C0.5\n%\nM30",
            3,
        ),
        // Two zero modes.
        ("M48\nMETRIC,TZ\nMETRIC,LZ\nT1C0.5\n%\nM30", 3),
        // A units change under a fixed digit format.
        (
            "M48\n;FILE_FORMAT=3:3\nMETRIC,TZ\nT1C0.5\n%\nT1\nX1000Y1000\nM72\nX1000\nM30",
            8,
        ),
        // A diameter without a decimal point.
        ("M48\nMETRIC\nT1C1\n%\nM30", 3),
        // A tool redefined with another diameter.
        ("M48\nMETRIC\nT1C0.5\nT1C0.6\n%\nM30", 4),
    ];
    for (source, expected) in cases {
        let result = read(source);
        assert!(
            matches!(result, Err(ExcellonError::Ambiguous { line, .. }) if line == expected),
            "{source:?} gave {result:?}"
        );
    }
}

#[test]
fn tools_must_be_defined_selected_and_positive() {
    assert_eq!(
        decimal("T2\nX1.0Y1.0"),
        Err(ExcellonError::UnknownTool { line: 6, tool: 2 })
    );
    assert_eq!(
        read("M48\nMETRIC\nT1C0.5\n%\nX1.0Y1.0\nM30"),
        Err(ExcellonError::NoToolSelected { line: 5 })
    );
    assert_eq!(
        decimal("T0\nX1.0Y1.0"),
        Err(ExcellonError::NoToolSelected { line: 7 })
    );
    assert_eq!(
        read("M48\nMETRIC\nT1C0.000\n%\nM30"),
        Err(ExcellonError::InvalidDiameter { line: 3 })
    );
    assert_eq!(
        read("M48\nMETRIC\nT1C-0.5\n%\nM30"),
        Err(ExcellonError::InvalidDiameter { line: 3 })
    );
    assert!(matches!(
        read("M48\nMETRIC\nT0C0.5\n%\nM30"),
        Err(ExcellonError::Unsupported { line: 3, .. })
    ));
    assert!(matches!(
        read("M48\nMETRIC\nT1F100\n%\nM30"),
        Err(ExcellonError::Syntax { line: 3, .. })
    ));
}

#[test]
fn first_position_needs_both_axes() {
    assert_eq!(
        decimal("X1.0"),
        Err(ExcellonError::MissingAxis { line: 6, axis: 'Y' })
    );
    assert_eq!(
        decimal("Y1.0"),
        Err(ExcellonError::MissingAxis { line: 6, axis: 'X' })
    );
}

#[test]
fn invalid_numbers_are_refused() {
    let bodies = [
        "X1.2.3Y0.0",
        "X-Y1.0",
        "X1.0Y2.0Z3.0",
        "X1.0Y",
        "X1.0Y12345678901234567.0",
        "X1,0Y1.0",
    ];
    for body in bodies {
        let result = decimal(body);
        assert!(
            matches!(result, Err(ExcellonError::Syntax { line: 6, .. })),
            "{body:?} gave {result:?}"
        );
    }
    let sources = [
        "M48\nMETRIC\nT1Cabc\n%\nM30",
        "M48\n;FILE_FORMAT=a:b\nMETRIC,LZ\n%\nM30",
        "M48\nMETRIC,LZ,00x.000\n%\nM30",
        "M48\nFMAT,two\n%\nM30",
        "M48\n;FILE_FORMAT=2:4\nINCH,LZ\nT1C0.02\n%\nT1\nX1234567Y0\nM30",
    ];
    for source in sources {
        let result = read(source);
        assert!(
            matches!(result, Err(ExcellonError::Syntax { .. })),
            "{source:?} gave {result:?}"
        );
    }
}

#[test]
fn routing_incremental_and_unknown_commands_are_refused() {
    for body in [
        "G00X1.0Y1.0",
        "M15",
        "G01X2.0Y2.0",
        "G91",
        "R5X1.0",
        "G93X1.0Y1.0",
        "M70",
        "%",
        "G85X1.0Y1.0",
    ] {
        let result = decimal(body);
        assert!(
            matches!(result, Err(ExcellonError::Unsupported { line: 6, .. })),
            "{body:?} gave {result:?}"
        );
    }
    for header in ["ICI,ON", "FMAT,1", "FOO,1"] {
        let result = read(&format!(
            "M48\nMETRIC\n{header}\nT1C0.5\n%\nT1\nX1.0Y1.0\nM30"
        ));
        assert!(
            matches!(result, Err(ExcellonError::Unsupported { line: 3, .. })),
            "{header:?} gave {result:?}"
        );
    }
}

#[test]
fn machine_directives_and_messages_do_not_change_geometry() -> Result<(), ExcellonError> {
    let artwork = read(
        "; preamble\nM48\nVER,1\nATC,ON\nDETECT,ON\nICI,OFF\nINCH\nT1C0.0100\nM95\n\
         M47,Load plated tools\nT1\nX1.0Y2.0 ; inline\nM00\n; after the end\n",
    )?;
    assert!(at(flashes(&artwork)[0].0, 25.4, 50.8), "{artwork:?}");
    Ok(())
}

#[test]
fn header_and_termination_are_required() {
    assert_eq!(read(""), Err(ExcellonError::MissingHeader));
    assert_eq!(read("METRIC\nM48\n"), Err(ExcellonError::MissingHeader));
    assert_eq!(
        read("M48\nMETRIC\nT1C0.5\n"),
        Err(ExcellonError::MissingHeaderEnd)
    );
    assert_eq!(
        read("M48\nMETRIC\nT1C0.5\n%\nT1\nX1.0Y1.0\n"),
        Err(ExcellonError::MissingEnd)
    );
    assert!(matches!(
        read("M48\nMETRIC\nT1C0.5\n%\nT1\nX1.0Y1.0\nM30\nX2.0Y2.0\n"),
        Err(ExcellonError::Unsupported { line: 8, .. })
    ));
    assert!(matches!(
        read("M48\nMETRIC\nT1C0.5\nX1.0Y1.0\n%\nM30"),
        Err(ExcellonError::Unsupported { line: 4, .. })
    ));
    assert_eq!(read("M48\nMETRIC\n%\nM30\n"), Err(ExcellonError::NoMarks));
}

#[test]
fn unsafe_sizes_and_ranges_are_refused() {
    assert_eq!(
        Excellon.import(&vec![b' '; MAX_BYTES + 1]),
        Err(ExcellonError::TooLarge {
            bytes: MAX_BYTES + 1
        })
    );
    assert_eq!(
        Excellon.import(b"M48\n\xff\n%\nM30\n"),
        Err(ExcellonError::NotText)
    );
    assert_eq!(
        decimal(&"X1.0Y1.0\n".repeat(MAX_MARKS + 1)),
        Err(ExcellonError::TooManyMarks)
    );
    assert_eq!(
        decimal(&"G05\n".repeat(MAX_STATEMENTS)),
        Err(ExcellonError::TooManyStatements)
    );
    assert_eq!(
        decimal("X100000.1Y0.0"),
        Err(ExcellonError::OutOfRange { line: 6 })
    );
    assert_eq!(
        read("M48\nINCH\nT1C0.01\n%\nT1\nX4000.0Y0.0\nM30"),
        Err(ExcellonError::OutOfRange { line: 6 })
    );
    assert!(matches!(
        read("M48\nMETRIC\nT1C100.001\n%\nM30"),
        Err(ExcellonError::InvalidDiameter { line: 3 })
    ));
}

#[test]
fn the_mark_limit_itself_is_accepted() -> Result<(), ExcellonError> {
    let artwork = decimal(&"X1.0Y1.0\n".repeat(MAX_MARKS))?;
    assert_eq!(artwork.primitives.len(), MAX_MARKS);
    Ok(())
}

#[test]
fn records_keep_order_unknown_data_and_dropped_tool_parameters() -> Result<(), ExcellonError> {
    let file = parser::parse(
        "M48\n;FILE_FORMAT=3:3\nMETRIC,LZ\nT1F200S30C0.800 ; first\nFOO,1\n%\nT1\n\
         X1.0Y2.0\nM30\n; done\n",
    )?;
    assert_eq!(file.header.len(), 4, "{file:?}");
    let Statement::ToolDefinition(tool) = &file.header[2].statement else {
        panic!("{file:?}");
    };
    let letters: String = tool.parameters.iter().map(|p| p.letter).collect();
    assert_eq!(letters, "FS");
    assert_eq!(tool.diameter.fraction.as_deref(), Some("800"));
    assert_eq!(file.header[2].comment.as_deref(), Some(" first"));
    assert_eq!(
        file.header[3].statement,
        Statement::Unknown("FOO,1".to_owned())
    );
    assert_eq!(file.header_end, HeaderEnd::Percent);
    assert_eq!(
        file.end,
        Some(ProgramEnd {
            line: 9,
            code: EndCode::Rewind
        })
    );
    assert_eq!(file.trailer.len(), 1);
    assert!(matches!(
        ArtworkMapper.to_model(&file),
        Err(ExcellonError::Unsupported { line: 5, .. })
    ));
    Ok(())
}

#[test]
fn errors_convert_to_invalid_data() {
    let error = io::Error::from(ExcellonError::MissingEnd);
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(error.to_string().contains("M30"));
    assert_eq!(FORMAT.id, "excellon");
}
