use super::*;

#[test]
fn parses_ri_data_in_hz_and_swaps_the_two_port_middle_targets() {
    let lines = lines(&[
        "! comment",
        "# GHZ S RI R 50",
        "1 11 1 21 2 12 3 22 4 ! trailing comment",
    ]);
    let mut candidate = SParameterCandidate::default();

    parse_touchstone_s_parameters(&lines, 2, &mut candidate)
        .unwrap_or_else(|error| panic!("parse failed: {error}"));

    assert_point(candidate.parameter(0, 0), 1.0e9, 11.0, 1.0);
    assert_point(candidate.parameter(0, 1), 1.0e9, 12.0, 3.0);
    assert_point(candidate.parameter(1, 0), 1.0e9, 21.0, 2.0);
    assert_point(candidate.parameter(1, 1), 1.0e9, 22.0, 4.0);
    assert_eq!(candidate.port_references, [50.0, 50.0]);
}

#[test]
fn converts_magnitude_angle_and_frequency_units() {
    let lines = lines(&["# MHz S MA R 75", "2 2 90"]);
    let mut candidate = SParameterCandidate::default();

    parse_touchstone_s_parameters(&lines, 1, &mut candidate)
        .unwrap_or_else(|error| panic!("parse failed: {error}"));

    assert_point(candidate.parameter(0, 0), 2.0e6, 0.0, 2.0);
    assert_eq!(candidate.port_references, [75.0]);
}

#[test]
fn converts_decibel_angle_to_rectangular() {
    let lines = lines(&["# kHz S DB R 25", "3 20 180"]);
    let mut candidate = SParameterCandidate::default();

    parse_touchstone_s_parameters(&lines, 1, &mut candidate)
        .unwrap_or_else(|error| panic!("parse failed: {error}"));

    assert_point(candidate.parameter(0, 0), 3.0e3, -10.0, 0.0);
}

#[test]
fn continues_an_incomplete_record_on_the_next_data_line() {
    let lines = lines(&["# HZ S RI R 50", "10 1 2 3 4", "5 6 7 8"]);
    let mut candidate = SParameterCandidate::default();

    parse_touchstone_s_parameters(&lines, 2, &mut candidate)
        .unwrap_or_else(|error| panic!("parse failed: {error}"));

    assert_point(candidate.parameter(0, 0), 10.0, 1.0, 2.0);
    assert_point(candidate.parameter(1, 0), 10.0, 3.0, 4.0);
    assert_point(candidate.parameter(0, 1), 10.0, 5.0, 6.0);
    assert_point(candidate.parameter(1, 1), 10.0, 7.0, 8.0);
}

#[test]
fn keeps_completed_pairs_when_a_later_pair_is_invalid() {
    let lines = lines(&["# HZ S RI R 50", "10 1 2 invalid 4"]);
    let mut candidate = SParameterCandidate::default();

    parse_touchstone_s_parameters(&lines, 2, &mut candidate)
        .unwrap_or_else(|error| panic!("parse failed: {error}"));

    assert_point(candidate.parameter(0, 0), 10.0, 1.0, 2.0);
    assert!(
        candidate
            .parameter(0, 1)
            .is_some_and(<[ComplexPoint]>::is_empty)
    );
    assert!(
        candidate
            .parameter(1, 0)
            .is_some_and(<[ComplexPoint]>::is_empty)
    );
    assert!(
        candidate
            .parameter(1, 1)
            .is_some_and(<[ComplexPoint]>::is_empty)
    );
}

#[test]
fn second_option_line_stops_the_scan_and_keeps_first_reference() {
    let lines = lines(&["# HZ S RI R 40", "1 1 2", "# GHZ S RI R 90", "2 3 4"]);
    let mut candidate = SParameterCandidate::default();

    parse_touchstone_s_parameters(&lines, 1, &mut candidate)
        .unwrap_or_else(|error| panic!("parse failed: {error}"));

    let parameter = candidate
        .parameter(0, 0)
        .unwrap_or_else(|| panic!("parameter missing"));
    assert_eq!(parameter.len(), 1);
    assert_point(Some(parameter), 1.0, 1.0, 2.0);
    assert_eq!(candidate.port_references, [40.0]);
}

#[test]
fn blank_comment_and_separator_rows_are_no_ops() {
    let lines = lines(&["", "! comment", "* separator", ". separator"]);
    let mut candidate = SParameterCandidate {
        port_count: 1,
        parameters: vec![vec![ComplexPoint::new(1.0, 2.0, 3.0)]],
        port_references: vec![99.0],
    };

    parse_touchstone_s_parameters(&lines, 1, &mut candidate)
        .unwrap_or_else(|error| panic!("parse failed: {error}"));

    assert!(candidate.parameters[0].is_empty());
    assert_eq!(candidate.port_references, [0.0]);
}

#[test]
fn overflow_does_not_clear_the_existing_candidate() {
    let mut candidate = SParameterCandidate {
        port_count: 1,
        parameters: vec![vec![ComplexPoint::new(1.0, 2.0, 3.0)]],
        port_references: vec![50.0],
    };
    let original = candidate.clone();

    let error = parse_touchstone_s_parameters(&[], usize::MAX, &mut candidate)
        .expect_err("the square must overflow");

    assert_eq!(error, TouchstoneParseError::PortCountOverflow(usize::MAX));
    assert_eq!(candidate, original);
}

fn lines(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn assert_point(points: Option<&[ComplexPoint]>, frequency: f64, real: f64, imaginary: f64) {
    let point = points
        .and_then(|values| values.first())
        .unwrap_or_else(|| panic!("point missing"));
    assert_close(point.frequency, frequency);
    assert_close(point.first, real);
    assert_close(point.second, imaginary);
}

fn assert_close(actual: f64, expected: f64) {
    let scale = expected.abs().max(1.0);
    assert!((actual - expected).abs() <= scale * 1.0e-12);
}
