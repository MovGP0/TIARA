use super::*;

#[test]
fn every_curve_import_error_kind_has_specific_text() {
    let cases = [
        (
            CurveImportErrorKind::EmptyDelimiter,
            "the field delimiter is empty",
        ),
        (
            CurveImportErrorKind::MissingRow { row_index: 2 },
            "row 2 does not exist",
        ),
        (
            CurveImportErrorKind::MissingField {
                row_index: 2,
                field_index: 3,
            },
            "field 3 does not exist in row 2",
        ),
        (
            CurveImportErrorKind::InvalidNumber {
                row_index: 2,
                field_index: 3,
                value: "bad".to_owned(),
            },
            "field 3 in row 2 is not a number: bad",
        ),
        (
            CurveImportErrorKind::InvalidChannel {
                row_index: 2,
                field_index: 3,
                value: "-1".to_owned(),
            },
            "field 3 in row 2 is not a positive channel number: -1",
        ),
        (
            CurveImportErrorKind::WrongParser { format_code: 9 },
            "format 9 does not use this parser",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

#[derive(Debug, Default)]
struct RecordingObserver {
    progress: Vec<u8>,
    cancel_after_reports: Option<usize>,
}

impl CurveImportObserver for RecordingObserver {
    fn is_cancelled(&self) -> bool {
        self.cancel_after_reports
            .is_some_and(|limit| self.progress.len() >= limit)
    }

    fn report_progress(&mut self, percentage: u8) {
        self.progress.push(percentage);
    }
}

#[test]
fn dispatcher_rejects_unsupported_code_without_parser_activity() {
    let lines = lines(&["0,1"]);
    let request = request(0, &lines, 0, ",");
    let mut observer = RecordingObserver::default();

    let outcome = dispatch_curve_import(&request, &mut observer);

    assert_eq!(outcome, Ok(CurveImportOutcome::UnsupportedFormat(0)));
    assert!(observer.progress.is_empty());
}

#[test]
fn dispatcher_routes_each_supported_format_code() {
    for format_code in [1, 2, 7] {
        let lines = lines(&["0,1"]);
        let request = request(format_code, &lines, 0, ",");
        assert_imported_format(request, format_code);
    }

    let cases = [
        (3, vec!["1,1,0,0,0"]),
        (4, vec!["1,0,0"]),
        (5, vec!["1,0,0"]),
        (6, vec!["1,ignored,0,0"]),
    ];
    for (format_code, values) in cases {
        let lines = lines(&values);
        let request = request(format_code, &lines, 0, ",");
        assert_imported_format(request, format_code);
    }

    let paired_lines = lines(&["1,0,0", "2,0,0"]);
    assert_imported_format(request(8, &paired_lines, 0, ","), 8);

    let fourier_lines = lines(&["Fourier", "1,0,0"]);
    assert_imported_format(request(9, &fourier_lines, 1, ","), 9);
}

#[test]
fn time_series_uses_matching_header_and_routes_to_active_diagram() {
    let lines = lines(&["Time,Input,Output", "0,1,2", "1,3,4"]);
    let mut request = request(7, &lines, 1, ",");
    request.insert_into_active_diagram = true;
    let mut observer = RecordingObserver::default();

    let outcome = parse_time_series_curves(&request, &mut observer);

    let CurveImportOutcome::Imported(result) = outcome.expect("the rows must parse") else {
        panic!("the import must complete");
    };
    assert_eq!(
        result.destination,
        CurveImportDestination::ActiveDiagram(CurveDomain::Time)
    );
    let CurveImportData::TimeSeries {
        independent_values,
        curves,
    } = result.data
    else {
        panic!("the result must contain time data");
    };
    assert_eq!(independent_values, vec![0.0, 1.0]);
    assert_eq!(curves[0].name, "Input");
    assert_eq!(curves[0].values, vec![1.0, 3.0]);
    assert_eq!(curves[1].name, "Output");
    assert_eq!(curves[1].values, vec![2.0, 4.0]);
    assert_eq!(observer.progress.last(), Some(&100));
}

#[test]
fn time_series_cancellation_discards_partial_result() {
    let lines = lines(&["0,1", "1,2"]);
    let request = request(1, &lines, 0, ",");
    let mut observer = RecordingObserver {
        cancel_after_reports: Some(1),
        ..RecordingObserver::default()
    };

    let outcome = parse_time_series_curves(&request, &mut observer);

    assert_eq!(outcome, Ok(CurveImportOutcome::Cancelled));
    assert_eq!(observer.progress, vec![0]);
}

#[test]
fn paired_ac_rows_convert_decibels_and_degrees() {
    let lines = lines(&["header", "1,0,0,20,180", "2,6,90,40,-90"]);
    let mut request = request(8, &lines, 1, ",");
    request.amplitude_in_decibels = true;
    let mut observer = RecordingObserver::default();

    let outcome = parse_frequency_domain_curves(&request, &mut observer);

    let CurveImportOutcome::Imported(result) = outcome.expect("the rows must parse") else {
        panic!("the import must complete");
    };
    let CurveImportData::FrequencyDomain {
        frequencies,
        curves,
    } = result.data
    else {
        panic!("the result must contain frequency data");
    };
    assert_eq!(frequencies, vec![1.0, 2.0]);
    assert_close(curves[0].values[0].magnitude, 1.0);
    assert_close(
        curves[0].values[1].phase_radians,
        std::f64::consts::FRAC_PI_2,
    );
    assert_close(curves[1].values[0].magnitude, 10.0);
    assert_close(curves[1].values[1].magnitude, 100.0);
    assert_close(
        curves[1].values[1].phase_radians,
        -std::f64::consts::FRAC_PI_2,
    );
}

#[test]
fn indexed_ac_rows_skip_other_field_counts_and_group_channels() {
    let lines = lines(&["10,1,2,0,90", "ignored,row", "10,2,3,0,-90", "20,1,4,0,180"]);
    let request = request(3, &lines, 0, ",");
    let mut observer = RecordingObserver::default();

    let outcome = parse_frequency_domain_curves(&request, &mut observer);

    let CurveImportOutcome::Imported(result) = outcome.expect("the rows must parse") else {
        panic!("the import must complete");
    };
    let CurveImportData::FrequencyDomain {
        frequencies,
        curves,
    } = result.data
    else {
        panic!("the result must contain frequency data");
    };
    assert_eq!(frequencies, vec![10.0, 20.0]);
    assert_eq!(curves.len(), 2);
    assert_close(
        curves[0].values[0].phase_radians,
        std::f64::consts::FRAC_PI_2,
    );
    assert_close(
        curves[1].values[0].phase_radians,
        -std::f64::consts::FRAC_PI_2,
    );
}

#[test]
fn discrete_fourier_uses_specialized_target_and_ignores_insert_option() {
    let lines = lines(&["Imported Fourier,ignored", "1;0;0", "2;20;180"]);
    let mut request = request(9, &lines, 1, ";");
    request.amplitude_in_decibels = true;
    request.display_format = 4;
    request.insert_into_active_diagram = true;
    let mut observer = RecordingObserver::default();

    let outcome = parse_discrete_fourier_curves(&request, &mut observer);

    let CurveImportOutcome::Imported(result) = outcome.expect("the rows must parse") else {
        panic!("the import must complete");
    };
    assert_eq!(
        result.destination,
        CurveImportDestination::FourierDiagram {
            display_format: 4,
            label: "Imported Fourier,ignored".to_owned(),
        }
    );
    let CurveImportData::FrequencyDomain { curves, .. } = result.data else {
        panic!("the result must contain frequency data");
    };
    assert_close(curves[0].values[1].magnitude, 10.0);
    assert_close(curves[0].values[1].phase_radians, std::f64::consts::PI);
}

#[test]
fn numeric_error_preserves_rows_that_completed_before_it() {
    let lines = lines(&["0,1", "1,bad"]);
    let request = request(1, &lines, 0, ",");
    let mut observer = RecordingObserver::default();

    let error = parse_time_series_curves(&request, &mut observer)
        .expect_err("the invalid number must propagate");

    assert_eq!(
        error.kind,
        CurveImportErrorKind::InvalidNumber {
            row_index: 1,
            field_index: 1,
            value: "bad".to_owned(),
        }
    );
    let CurveImportData::TimeSeries {
        independent_values,
        curves,
    } = error.partial.data
    else {
        panic!("the partial result must contain time data");
    };
    assert_eq!(independent_values, vec![0.0]);
    assert_eq!(curves[0].values, vec![1.0]);
}

fn lines(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn request<'a>(
    format_code: u8,
    lines: &'a [String],
    skip_rows: usize,
    delimiter: &'a str,
) -> CurveImportRequest<'a> {
    CurveImportRequest {
        format_code,
        lines,
        skip_rows,
        delimiter,
        amplitude_in_decibels: false,
        display_format: 0,
        insert_into_active_diagram: false,
    }
}

fn assert_imported_format(request: CurveImportRequest<'_>, expected_format: u8) {
    let mut observer = RecordingObserver::default();
    let outcome = dispatch_curve_import(&request, &mut observer);
    assert!(matches!(
        outcome,
        Ok(CurveImportOutcome::Imported(CurveImport {
            format_code,
            ..
        })) if format_code == expected_format
    ));
}

fn assert_close(actual: f64, expected: f64) {
    let tolerance = f64::EPSILON.max(expected.abs() * 1e-12);
    assert!((actual - expected).abs() <= tolerance);
}
