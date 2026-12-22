use super::{AxisFont, AxisNumberFormat, AxisPresentation, AxisScale};

fn presentation() -> AxisPresentation {
    let font = AxisFont {
        family: "Arial".into(),
        size_points: 10,
        bold: false,
        italic: false,
        underline: false,
        strikeout: false,
        color: None,
    };
    AxisPresentation {
        lower: 1.0,
        upper: 1000.0,
        scale: AxisScale::Logarithmic,
        divisions: 4,
        precision: 3,
        number_format: AxisNumberFormat::General,
        divide_by_factor: 1.0,
        title: "Frequency [Hz]".into(),
        axis_font: font.clone(),
        number_font: font,
        manual_scale: true,
    }
}

#[test]
fn accepted_axis_keeps_all_fields_and_normalizes_equal_limits() -> Result<(), String> {
    let mut staged = presentation();
    staged.number_font.color = Some("#a1B2c3".into());
    staged.axis_font.bold = true;
    assert_eq!(staged.clone().validated()?, staged);
    staged.lower = 2.5;
    staged.upper = 2.5;
    let accepted = staged.clone().validated()?;
    assert!((accepted.upper - (2.5 + 1e-9)).abs() < f64::EPSILON);
    assert!((staged.upper - 2.5).abs() < f64::EPSILON);
    staged.precision = 0;
    staged.number_format = AxisNumberFormat::Fixed;
    assert!(staged.validated().is_ok());
    Ok(())
}

#[test]
fn imported_number_formats_accept_the_automatic_divisor() -> Result<(), String> {
    for (number_format, name) in [
        (AxisNumberFormat::Decimal, "decimal"),
        (AxisNumberFormat::Engineering, "engineering"),
        (AxisNumberFormat::ArchiveScientific, "archiveScientific"),
    ] {
        let mut staged = presentation();
        staged.number_format = number_format;
        staged.precision = 0;
        staged.divide_by_factor = 0.0;
        assert_eq!(staged.clone().validated()?, staged);
        assert_eq!(
            serde_json::to_value(staged).map_err(|error| error.to_string())?["numberFormat"],
            name
        );
    }
    Ok(())
}
#[test]
fn axis_refuses_invalid_ranges_and_fonts_without_mutating_the_draft() {
    let mut invalid = Vec::new();
    for (lower, upper) in [
        (f64::NAN, 2.0),
        (1.0, f64::INFINITY),
        (3.0, 2.0),
        (0.0, 2.0),
        (1e20, 1e20),
    ] {
        let mut axis = presentation();
        axis.lower = lower;
        axis.upper = upper;
        invalid.push(axis);
    }
    for divisions in [0, 21] {
        let mut axis = presentation();
        axis.divisions = divisions;
        invalid.push(axis);
    }
    for factor in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::MIN_POSITIVE] {
        let mut axis = presentation();
        axis.divide_by_factor = factor;
        invalid.push(axis);
    }
    let mut axis = presentation();
    axis.lower = 1e100;
    axis.upper = f64::from_bits(axis.lower.to_bits() + 1);
    invalid.push(axis);
    let mut axis = presentation();
    axis.number_font.color = Some("url(invalid)".into());
    invalid.push(axis);
    let mut axis = presentation();
    axis.axis_font.family.clear();
    invalid.push(axis);
    let mut axis = presentation();
    axis.axis_font.size_points = 0;
    invalid.push(axis);
    let mut axis = presentation();
    axis.precision = 0;
    invalid.push(axis);
    let mut axis = presentation();
    axis.title = "x".repeat(1025);
    invalid.push(axis);
    for axis in invalid {
        assert!(axis.validated().is_err());
    }
    assert!(serde_json::from_str::<AxisScale>("\"invented\"").is_err());
    assert!(serde_json::from_str::<AxisNumberFormat>("\"invented\"").is_err());
}

#[test]
fn both_axis_fonts_keep_every_alpha_byte_through_validation_and_transport() {
    for alpha in 0..=255_u8 {
        let mut staged = presentation();
        staged.axis_font.color = Some(format!("#123456{alpha:02x}"));
        staged.number_font.color = Some(format!("#a1B2c3{alpha:02X}"));
        let source = staged.clone();
        let accepted = staged.clone().validated().unwrap();
        assert_eq!(accepted, source);
        let json = serde_json::to_value(&accepted).unwrap();
        assert_eq!(
            json["axisFont"]["color"],
            source.axis_font.color.as_deref().unwrap()
        );
        assert_eq!(
            json["numberFont"]["color"],
            source.number_font.color.as_deref().unwrap()
        );
        let restored = serde_json::from_value::<AxisPresentation>(json).unwrap();
        assert_eq!(restored.validated().unwrap(), source);
        assert_eq!(staged, source);
    }
}

#[test]
fn malformed_rgba_colors_do_not_change_the_staged_axis() {
    for color in [
        "#1234567",
        "#123456789",
        "#123456zz",
        "12345678",
        "#1234",
        " #12345678",
    ] {
        for title in [true, false] {
            let mut staged = presentation();
            if title {
                staged.axis_font.color = Some(color.into());
            } else {
                staged.number_font.color = Some(color.into());
            }
            let before = staged.clone();
            assert!(
                staged
                    .clone()
                    .validated()
                    .unwrap_err()
                    .contains("font color")
            );
            assert_eq!(staged, before);
        }
    }
}
