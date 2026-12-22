use super::*;

fn export(sheet: &Sheet, requests: &StockExportAnalyses) -> Result<GeneratedNetlist, String> {
    StockCircuitExporter.generate(
        SpiceTarget::Xyce,
        MacroMode::Reference,
        sheet.document(),
        requests,
        &"Stock circuit".into(),
    )
}

fn ac_request(sweep: Sweep) -> StockExportAnalyses {
    StockExportAnalyses {
        ac_transfer: Some(Analysis::Ac {
            sweep,
            points: 17,
            from: "1k".into(),
            to: "10k".into(),
        }),
        ..Default::default()
    }
}

fn dc_request(from: &str, to: &str, step: &str) -> StockExportAnalyses {
    StockExportAnalyses {
        dc_transfer: Some(dc_sweep::Request {
            main: DcSweepRange {
                source: "v1".into(),
                from: from.into(),
                to: to.into(),
                step: step.into(),
            },
            nested: None,
        }),
        ..Default::default()
    }
}

fn print_line(kind: &str) -> String {
    format!(".PRINT {kind} FORMAT=CSV PRECISION=17 V(1) I(V1) I(R1) I(C1) I(L1)")
}

#[test]
fn stock_cards_preserve_values_pins_and_ideal_elements_without_inventing_an_analysis() {
    let sheet = circuit();
    let before = sheet.document().clone();
    let output = export(&sheet, &StockExportAnalyses::default()).unwrap();
    assert!(StockCircuitExporter::supports(SpiceTarget::Xyce));
    for ((line, label), expected) in output
        .statements
        .iter()
        .zip(["V1", "R1", "C1", "L1"])
        .zip([10.0, 2000.0, 100e-9, 1e-3])
    {
        let words = line.split_whitespace().collect::<Vec<_>>();
        assert_eq!(&words[..3], [label, "1", "0"]);
        assert_eq!(words.len(), 4);
        assert!(words[3].contains('e'));
        assert!((words[3].parse::<f64>().unwrap() / expected - 1.0).abs() < 1e-12);
    }
    let text = assemble_netlist(SpiceTarget::Xyce, AnalysisSelection::default(), &output);
    assert!(text.starts_with("Stock circuit (Xyce format)\nV1"));
    assert!(text.ends_with("\n.END\n"));
    for absent in [
        ".TRAN", ".AC", ".DC", ".PRINT", ".LIB", "SIMETRIX", "Rser=", "ESR=",
    ] {
        assert!(!text.contains(absent));
    }
    assert!(sheet.document().same_contents(&before));
}

#[test]
fn transient_has_a_separate_output_interval_and_a_schedule_anchored_at_display_start() {
    for initial_state in [
        TransientInitialState::OperatingPoint,
        TransientInitialState::Zero,
    ] {
        let output = export(
            &circuit(),
            &StockExportAnalyses {
                transient: Some(Analysis::TransientConfigured {
                    max_step: None,
                    integration: None,
                    step: "0.1u".into(),
                    stop: "10u".into(),
                    start: "1.05u".into(),
                    initial_state,
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let directive = output.analysis.transient.unwrap();
        let lines = directive.lines().collect::<Vec<_>>();
        let words = lines[0].split_whitespace().collect::<Vec<_>>();
        assert_eq!(words[0], ".TRAN");
        for (word, expected) in words[1..5].iter().zip([0.1e-6, 10e-6, 1.05e-6, 0.1e-6]) {
            assert!((word.parse::<f64>().unwrap() / expected - 1.0).abs() < 1e-12);
        }
        let zero = initial_state == TransientInitialState::Zero;
        assert_eq!(words.get(5).copied(), zero.then_some("UIC"));
        assert_eq!(
            lines[1],
            ".OPTIONS OUTPUT INITIAL_INTERVAL=1e-7 1.05e-6 1e-7"
        );
        assert_eq!(lines[2], print_line("TRAN"));
        for line in &output.statements[2..] {
            assert_eq!(line.contains("IC=0"), zero);
        }
    }
}

#[test]
fn ac_scales_keep_point_counts_and_negative_sources_keep_dc_polarity_and_ac_phase() {
    let mut sheet = circuit();
    let voltage = sheet.document().parts()[0].id;
    sheet.set_value(voltage, "-10");
    for sweep in [Sweep::Linear, Sweep::Decade, Sweep::Octave] {
        let output = export(&sheet, &ac_request(sweep)).unwrap();
        assert_eq!(output.statements[0], "V1 1 0 -1e1 AC 1e1 180");
        assert_eq!(
            output.analysis.ac_transfer,
            Some(format!(
                ".AC {} 17 1e3 1e4\n{}",
                sweep.word(),
                print_line("AC")
            ))
        );
        let source = spice_netlist::Netlist {
            lines: vec![output.statements[0].clone(), "R1 1 0 1k".into()],
            ..Default::default()
        };
        let dc = crate::dc_solver::operating_point(&source).unwrap();
        assert!((dc.column("V(1)").unwrap()[0] + 10.0).abs() < 1e-10);
        let ac = crate::ac_solver::ac_sweep(&source, Sweep::Linear, 1, 1000.0, 1000.0).unwrap();
        assert!((ac.column("V(1)").unwrap()[0] - 10.0).abs() < 1e-10);
        assert!((ac.column("P(1)").unwrap()[0].abs() - 180.0).abs() < 1e-10);
    }
}

#[test]
fn dc_lists_keep_nondividing_endpoints_and_descending_order_with_matching_prints() {
    for (from, to, step, expected) in [
        ("0", "1", "0.3", vec![0.0, 0.3, 0.6, 0.9, 1.0]),
        ("1", "0", "-0.3", vec![1.0, 0.7, 0.4, 0.1, 0.0]),
    ] {
        let output = export(&circuit(), &dc_request(from, to, step)).unwrap();
        let directive = output.analysis.dc_transfer.unwrap();
        let (sweep, print) = directive.split_once('\n').unwrap();
        assert!(sweep.starts_with(".DC V1 LIST "));
        let actual = sweep
            .split_whitespace()
            .skip(3)
            .map(|word| word.parse::<f64>().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(actual.len(), expected.len());
        for (value, expected) in actual.iter().zip(expected) {
            assert!((value - expected).abs() < 1e-12);
        }
        assert_eq!(print, print_line("DC"));
        assert!(!directive.contains("DEVICE") && !directive.contains("SWEEP"));
    }
}

#[test]
fn nested_linear_and_logarithmic_sweeps_use_xyce_source_lists_and_exact_point_counts() {
    let mut sheet = circuit();
    sheet.place_pinned_with_value("V", Point::new(30, 3), pins("V"), "1");
    sheet.draw_wire(Point::new(30, 0), Point::new(0, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(30, 6), Point::new(0, 6), WireKind::Wire);
    for (nested, expected) in [
        (
            dc_sweep::NestedSweep::Linear(DcSweepRange {
                source: "v2".into(),
                from: "3".into(),
                to: "1".into(),
                step: "-1".into(),
            }),
            vec![3.0, 2.0, 1.0],
        ),
        (
            dc_sweep::NestedSweep::Logarithmic(dc_sweep::LogarithmicRange {
                source: "v2".into(),
                from: "1m".into(),
                to: "100m".into(),
                points: 3,
            }),
            vec![1e-3, 10e-3, 100e-3],
        ),
    ] {
        let mut requests = dc_request("10", "0", "-5");
        requests.dc_transfer.as_mut().unwrap().nested = Some(nested);
        let output = export(&sheet, &requests).unwrap();
        let directive = output.analysis.dc_transfer.unwrap();
        let sweep = directive.lines().next().unwrap();
        let (main, outer) = sweep.split_once(" V2 LIST ").unwrap();
        assert_eq!(main, ".DC V1 LIST 1e1 5e0 0e0");
        let actual = outer
            .split_whitespace()
            .map(|word| word.parse::<f64>().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(actual.len(), expected.len());
        for (value, expected) in actual.iter().zip(expected) {
            assert!((value / expected - 1.0).abs() < 1e-12);
        }
    }
}

#[test]
fn multiple_active_analysis_types_are_refused_before_the_engine_can_ignore_one() {
    let mut requests = ac_request(Sweep::Linear);
    requests.transient = Some(Analysis::Transient {
        step: "1n".into(),
        stop: "1u".into(),
        start: "0".into(),
    });
    let error = export(&circuit(), &requests).unwrap_err();
    assert!(error.contains("Xyce") && error.contains("one selected analysis"));
    requests.dc_transfer = dc_request("0", "1", "1").dc_transfer;
    assert!(
        export(&circuit(), &requests)
            .unwrap_err()
            .contains("one selected analysis")
    );
    requests.ac_transfer = None;
    assert!(
        export(&circuit(), &requests)
            .unwrap_err()
            .contains("one selected analysis")
    );
}

#[test]
fn long_dc_lists_use_continuations_without_changing_the_last_sample() {
    let output = export(&circuit(), &dc_request("0", "20", "1")).unwrap();
    let directive = output.analysis.dc_transfer.unwrap();
    let (sweep, print) = directive.split_once("\n.PRINT").unwrap();
    assert!(sweep.contains("\n+ "));
    let actual = sweep
        .split_whitespace()
        .skip(3)
        .filter(|word| *word != "+")
        .map(|word| word.parse::<f64>().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(actual, (0..=20).map(f64::from).collect::<Vec<_>>());
    assert_eq!(format!(".PRINT{print}"), print_line("DC"));
}

#[test]
fn invalid_sources_and_excessive_requests_are_refused_by_name() {
    let mut sheet = circuit();
    let voltage = sheet.document().parts()[0].id;
    sheet.set_value(voltage, "PULSE(0 1 0 1n 1n 1m 2m)");
    assert!(
        export(&sheet, &StockExportAnalyses::default())
            .unwrap_err()
            .contains("V1")
    );
    let mut requests = dc_request("0", "1", "0.5");
    requests.dc_transfer.as_mut().unwrap().main.source = "missing".into();
    assert!(
        export(&circuit(), &requests)
            .unwrap_err()
            .contains("missing")
    );
    assert!(
        export(&circuit(), &dc_request("0", "100000", "1"))
            .unwrap_err()
            .contains("100000")
    );
}
