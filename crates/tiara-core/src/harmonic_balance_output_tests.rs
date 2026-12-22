use super::{
    ComplexValue, FrequencyRecord, HarmonicBalanceAnalysis, HarmonicBalanceDiagramHost,
    HarmonicBalanceMeter, HarmonicBalanceOutput, HarmonicBalanceOutputError,
    HarmonicBalancePlotData, HarmonicBalanceRunArtifacts, HarmonicBalanceRunError,
    HarmonicBalanceRunOutcome, HarmonicBalanceRunPlan, HarmonicBalanceRunRequest,
    HarmonicBalanceRuntime, largest_base_frequency, parse_harmonic_balance_output,
};

#[test]
fn every_harmonic_balance_output_error_has_specific_text() {
    let cases = [
        (
            HarmonicBalanceOutputError::ResultNotFound,
            "HB result not found",
        ),
        (
            HarmonicBalanceOutputError::NetlistError {
                diagnostic: "bad netlist".to_owned(),
            },
            "Netlist error",
        ),
        (
            HarmonicBalanceOutputError::InvalidHeader,
            "Invalid HB result header",
        ),
        (
            HarmonicBalanceOutputError::InvalidNumber {
                line: 3,
                value: "bad".to_owned(),
            },
            "Invalid HB number 'bad' on line 3",
        ),
        (
            HarmonicBalanceOutputError::InvalidValueCount { line: 4 },
            "Invalid HB value count on line 4",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn every_harmonic_balance_run_error_has_specific_text() {
    let cases = [
        (HarmonicBalanceRunError::EmptyMeter, "Meter string is empty"),
        (
            HarmonicBalanceRunError::MeterNotFound("VM1".to_owned()),
            "Meter not found: VM1",
        ),
        (
            HarmonicBalanceRunError::InvalidInitializationMode(4),
            "HB init mode invalid parameter value (valid range: 1..3)",
        ),
        (
            HarmonicBalanceRunError::Runtime("simulator failed".to_owned()),
            "simulator failed",
        ),
        (
            HarmonicBalanceRunError::Output(HarmonicBalanceOutputError::InvalidHeader),
            "Invalid HB result header",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

#[derive(Default)]
struct Runtime {
    initialization_mode: i32,
    artifacts: Option<HarmonicBalanceRunArtifacts>,
    plan: Option<HarmonicBalanceRunPlan>,
}

#[derive(Default)]
struct DiagramHost(Option<HarmonicBalancePlotData>);

impl HarmonicBalanceDiagramHost for DiagramHost {
    fn replace_current_and_show(&mut self, data: HarmonicBalancePlotData) {
        self.0 = Some(data);
    }
}

impl HarmonicBalanceRuntime for Runtime {
    fn derive_initialization_mode(&mut self) -> i32 {
        self.initialization_mode
    }

    fn run(
        &mut self,
        plan: &HarmonicBalanceRunPlan,
    ) -> Result<HarmonicBalanceRunArtifacts, String> {
        self.plan = Some(plan.clone());
        Ok(self.artifacts.take().expect("test artifacts"))
    }
}

fn request(output_name: &str) -> HarmonicBalanceRunRequest {
    HarmonicBalanceRunRequest {
        harmonic_counts: vec![3, 1],
        base_frequencies: vec![1_000.0, 2_000.0],
        output_name: output_name.to_owned(),
        format_index: 1,
        initialization_option: None,
    }
}

fn meter() -> HarmonicBalanceMeter {
    HarmonicBalanceMeter {
        name: "OUT".to_owned(),
        positive_node: "n1".to_owned(),
        negative_node: Some("n2".to_owned()),
    }
}

#[test]
fn parses_complex_rows_and_skips_negative_frequencies_and_end_markers() {
    let source = "frequency a.real a.imag b.real b.imag\n\
                  -1 9 8 7 6\n\
                  1000 1 2 3 4\n\
                  End of sweep\n\
                  2000 5 6 7 8\n";

    let output = parse_harmonic_balance_output(Some(source), None).expect("valid output");

    assert_eq!(
        output,
        HarmonicBalanceOutput {
            records: vec![
                FrequencyRecord {
                    frequency: 1_000.0,
                    values: vec![ComplexValue::new(1.0, 2.0), ComplexValue::new(3.0, 4.0)],
                },
                FrequencyRecord {
                    frequency: 2_000.0,
                    values: vec![ComplexValue::new(5.0, 6.0), ComplexValue::new(7.0, 8.0)],
                },
            ],
            complex_value_count: 2,
        }
    );
}

#[test]
fn missing_result_extracts_netlist_error_tail_without_simulator_name() {
    let log = "startup\nXyce netlist error at R1\nXyce stopped";

    let error = parse_harmonic_balance_output(None, Some(log)).expect_err("netlist error");

    assert_eq!(
        error,
        HarmonicBalanceOutputError::NetlistError {
            diagnostic: " netlist error at R1\n stopped".to_owned(),
        }
    );
}

#[test]
fn missing_result_without_netlist_marker_reports_not_found() {
    assert_eq!(
        parse_harmonic_balance_output(None, Some("run stopped")).expect_err("missing"),
        HarmonicBalanceOutputError::ResultNotFound
    );
}

#[test]
fn row_must_match_complex_value_count_from_header() {
    let error = parse_harmonic_balance_output(Some("frequency a.real a.imag\n1000 1"), None)
        .expect_err("short row");

    assert_eq!(
        error,
        HarmonicBalanceOutputError::InvalidValueCount { line: 2 }
    );
}

#[test]
fn coordinator_builds_directives_runs_and_stores_parsed_output() {
    let mut analysis = HarmonicBalanceAnalysis::default();
    let mut runtime = Runtime {
        initialization_mode: 2,
        artifacts: Some(HarmonicBalanceRunArtifacts {
            cancelled: false,
            result: Some("frequency out.real out.imag\n1000 4 5".to_owned()),
            simulator_log: None,
        }),
        plan: None,
    };

    let outcome = analysis
        .configure_and_run(request("OUT"), &[meter()], &mut runtime)
        .expect("completed run");

    assert_eq!(outcome, HarmonicBalanceRunOutcome::Completed);
    assert_eq!(analysis.harmonic_counts, [3, 1]);
    assert_eq!(analysis.base_frequencies, [1_000.0, 2_000.0]);
    assert_eq!(analysis.voltage_expression, "V(n1,n2)");
    assert_eq!(analysis.output.records.len(), 1);
    assert_eq!(
        runtime.plan,
        Some(HarmonicBalanceRunPlan {
            options_directive: ".OPTIONS HBINT numfreq=3,1 TAHB=1".to_owned(),
            frequency_directive: ".HB 1000,2000".to_owned(),
            print_directive: ".PRINT HB V(n1,n2)".to_owned(),
            working_file_name: "circuit.cir".to_owned(),
            simulator_name: "xyce".to_owned(),
        })
    );
}

#[test]
fn unknown_meter_keeps_copied_request_and_cleared_results() {
    let mut analysis = HarmonicBalanceAnalysis {
        output: HarmonicBalanceOutput {
            records: vec![FrequencyRecord {
                frequency: 1.0,
                values: Vec::new(),
            }],
            complex_value_count: 0,
        },
        ..HarmonicBalanceAnalysis::default()
    };
    let mut runtime = Runtime::default();

    let error = analysis
        .configure_and_run(request("UNKNOWN"), &[meter()], &mut runtime)
        .expect_err("unknown meter");

    assert_eq!(
        error,
        HarmonicBalanceRunError::MeterNotFound("UNKNOWN".to_owned())
    );
    assert_eq!(analysis.output, HarmonicBalanceOutput::default());
    assert_eq!(analysis.harmonic_counts, [3, 1]);
    assert_eq!(analysis.output_name, "UNKNOWN");
    assert!(runtime.plan.is_none());
}

#[test]
fn cancelled_run_leaves_prior_results_cleared() {
    let mut analysis = HarmonicBalanceAnalysis::default();
    let mut runtime = Runtime {
        initialization_mode: 1,
        artifacts: Some(HarmonicBalanceRunArtifacts {
            cancelled: true,
            result: None,
            simulator_log: None,
        }),
        plan: None,
    };

    let outcome = analysis
        .configure_and_run(request("OUT"), &[meter()], &mut runtime)
        .expect("cancelled run");

    assert_eq!(outcome, HarmonicBalanceRunOutcome::Cancelled);
    assert_eq!(analysis.output, HarmonicBalanceOutput::default());
}

#[test]
fn largest_frequency_starts_at_zero_and_ignores_nan_and_negative_values() {
    assert!(largest_base_frequency(&[]).abs() < f64::EPSILON);
    assert!(largest_base_frequency(&[-5.0, -1.0]).abs() < f64::EPSILON);
    assert!((largest_base_frequency(&[f64::NAN, 3.0, 2.0]) - 3.0).abs() < f64::EPSILON);
}

#[test]
fn diagram_normalizes_frequency_converts_complex_values_and_maps_format() {
    let analysis = HarmonicBalanceAnalysis {
        base_frequencies: vec![1_000.0, 2_000.0],
        format_index: 1,
        output: HarmonicBalanceOutput {
            records: vec![FrequencyRecord {
                frequency: 1_000.0,
                values: vec![ComplexValue::new(3.0, 4.0), ComplexValue::new(0.0, -2.0)],
            }],
            complex_value_count: 2,
        },
        ..HarmonicBalanceAnalysis::default()
    };
    let mut host = DiagramHost::default();

    analysis.build_and_display_diagram(&mut host);

    let data = host.0.expect("diagram data");
    assert!((data.maximum_base_frequency - 2_000.0).abs() < f64::EPSILON);
    assert_eq!(data.display_mode, 2);
    assert!((data.records[0].normalized_frequency - 0.5).abs() < f64::EPSILON);
    assert!((data.records[0].values[0].magnitude - 5.0).abs() < f64::EPSILON);
    assert!((data.records[0].values[0].phase_radians - 4.0_f64.atan2(3.0)).abs() < f64::EPSILON);
    assert!(
        (data.records[0].values[1].phase_radians + std::f64::consts::FRAC_PI_2).abs()
            < f64::EPSILON
    );
}
