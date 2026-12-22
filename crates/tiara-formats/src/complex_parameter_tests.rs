use super::{
    ComplexCatalog, ComplexCatalogError, ComplexPoint, ComplexRepresentation, PhaseUnit,
    parse_complex_catalog, sort_nonreserved_points,
};

#[test]
fn every_complex_catalog_error_has_specific_text() {
    let cases = [
        (
            ComplexCatalogError::MissingPreamble,
            "The catalog preamble is incomplete.",
        ),
        (
            ComplexCatalogError::MissingMode,
            "The catalog has no representation marker.",
        ),
        (
            ComplexCatalogError::InvalidMode("X".to_owned()),
            "Invalid catalog mode: X",
        ),
        (
            ComplexCatalogError::MissingValue,
            "The catalog record is incomplete.",
        ),
        (
            ComplexCatalogError::MissingTerminator,
            "The catalog has no terminator.",
        ),
        (
            ComplexCatalogError::InvalidNumber("bad".to_owned()),
            "Invalid catalog number: bad",
        ),
        (
            ComplexCatalogError::Io("read failed".to_owned()),
            "read failed",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn writer_emits_exact_marker_for_each_representation_and_unit() {
    let point = ComplexPoint::new(1.0, 2.0, 3.0);
    let rectangular = ComplexCatalog::new(
        ComplexRepresentation::Rectangular,
        PhaseUnit::Degrees,
        vec![point],
    );
    let degrees = ComplexCatalog::new(
        ComplexRepresentation::Polar,
        PhaseUnit::Degrees,
        vec![point],
    );
    let radians = ComplexCatalog::new(
        ComplexRepresentation::Polar,
        PhaseUnit::Radians,
        vec![point],
    );

    assert!(rectangular.to_catalog_text().contains("\nA\n"));
    assert!(degrees.to_catalog_text().contains("\nD\n"));
    assert!(radians.to_catalog_text().contains("\nR\n"));
}

#[test]
fn parser_skips_blank_lines_and_accepts_engineering_numbers() {
    let source = "one\n\ntwo\nthree\nfour\nD\n1k\n2m\n90\n.@ end of file\n";
    let outcome = parse_complex_catalog(source);

    assert_eq!(outcome.error, None);
    assert_eq!(outcome.representation, Some(ComplexRepresentation::Polar));
    assert_eq!(outcome.phase_unit, Some(PhaseUnit::Degrees));
    assert_eq!(
        outcome.points,
        vec![ComplexPoint::new(1_000.0, 0.002, 90.0)]
    );
}

#[test]
fn parser_keeps_complete_records_before_a_later_failure() {
    let source = "one\ntwo\nthree\nfour\nA\n1\n2\n3\n4\nbad\n6\n";
    let outcome = parse_complex_catalog(source);

    assert_eq!(outcome.points, vec![ComplexPoint::new(1.0, 2.0, 3.0)]);
    assert_eq!(
        outcome.error,
        Some(ComplexCatalogError::InvalidNumber("bad".to_owned()))
    );
}

#[test]
fn representation_conversion_and_sort_keep_record_pairs() {
    let rectangular = ComplexPoint::new(1.0, 0.0, 2.0);
    let polar = rectangular.to_polar_degrees();
    assert!((polar.first - 2.0).abs() <= f64::EPSILON);
    assert!((polar.second - 90.0).abs() <= f64::EPSILON);
    let restored = polar.to_rectangular(PhaseUnit::Degrees);
    assert!(restored.first.abs() <= f64::EPSILON);
    assert!((restored.second - 2.0).abs() <= f64::EPSILON);

    let mut points = vec![
        ComplexPoint::default(),
        ComplexPoint::new(3.0, 30.0, 31.0),
        ComplexPoint::new(1.0, 10.0, 11.0),
        ComplexPoint::new(3.0, 32.0, 33.0),
    ];
    sort_nonreserved_points(&mut points);
    assert_eq!(
        points[1..]
            .iter()
            .map(|point| point.first)
            .collect::<Vec<_>>(),
        vec![10.0, 30.0, 32.0]
    );
}
