use super::*;

fn export(sheet: &Sheet, requests: &StockExportAnalyses) -> Result<GeneratedNetlist, String> {
    StockCircuitExporter.generate(
        SpiceTarget::Simetrix,
        MacroMode::Reference,
        sheet.document(),
        requests,
        &"Stock circuit".into(),
    )
}

fn with_second_source() -> Sheet {
    let mut sheet = circuit();
    sheet.place_pinned_with_value("V", Point::new(30, 3), pins("V"), "1");
    sheet.draw_wire(Point::new(30, 0), Point::new(0, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(30, 6), Point::new(0, 6), WireKind::Wire);
    sheet
}

fn main_range() -> DcSweepRange {
    DcSweepRange {
        source: "v1".into(),
        from: "10".into(),
        to: "0".into(),
        step: "-5".into(),
    }
}

#[test]
fn stock_values_pins_and_the_language_declaration_are_preserved() {
    let sheet = circuit();
    let before = sheet.document().clone();
    let output = export(&sheet, &StockExportAnalyses::default()).unwrap();
    assert!(StockCircuitExporter::supports(SpiceTarget::Simetrix));
    for ((line, label), expected) in output
        .statements
        .iter()
        .zip(["V1", "R1", "C1", "L1"])
        .zip([10.0_f64, 2000.0, 100e-9, 1e-3])
    {
        let words = line.split_whitespace().collect::<Vec<_>>();
        assert_eq!(&words[..3], [label, "1", "0"]);
        assert!(words[3].contains('e'));
        assert!((words[3].parse::<f64>().unwrap() / expected - 1.0).abs() < 1e-12);
        assert_eq!(
            &words[4..],
            if label == "C1" { &["ESR=0"][..] } else { &[] }
        );
    }
    let text = assemble_netlist(SpiceTarget::Simetrix, AnalysisSelection::default(), &output);
    assert!(text.starts_with("Stock circuit (SIMetrix format)\n*#SIMETRIX\n"));
    assert!(text.ends_with("\n.END\n"));
    assert!(!text.contains(".LIB") && !text.contains("Rser="));
    assert!(sheet.document().same_contents(&before));
}

#[test]
fn transient_keeps_storage_initial_conditions_output_start_and_maximum_step() {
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
                    step: "1u / 10".into(),
                    stop: "10u".into(),
                    start: "1u".into(),
                    initial_state,
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let words = output
            .analysis
            .transient
            .as_ref()
            .unwrap()
            .split_whitespace()
            .collect::<Vec<_>>();
        assert_eq!(words[0], ".TRAN");
        for (value, expected) in words[1..5]
            .iter()
            .zip([1e-6 / 10.0, 10e-6, 1e-6, 1e-6 / 10.0])
        {
            assert!((value.parse::<f64>().unwrap() / expected - 1.0).abs() < 1e-12);
        }
        let zero = initial_state == TransientInitialState::Zero;
        assert_eq!(words.get(5).copied(), zero.then_some("UIC"));
        for line in &output.statements[2..] {
            assert_eq!(line.contains("IC=0"), zero);
        }
    }
}

#[test]
fn ac_modes_and_negative_excitation_preserve_the_signed_source_without_swapping_pins() {
    let mut sheet = circuit();
    let voltage = sheet.document().parts()[0].id;
    sheet.set_value(voltage, "-10");
    for sweep in [Sweep::Linear, Sweep::Decade, Sweep::Octave] {
        let output = export(
            &sheet,
            &StockExportAnalyses {
                ac_transfer: Some(Analysis::Ac {
                    sweep,
                    points: 17,
                    from: "1k".into(),
                    to: "10k".into(),
                }),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(output.statements[0], "V1 1 0 -1e1 AC 1e1 180");
        assert_eq!(
            output.analysis.ac_transfer,
            Some(format!(".AC {} 17 1e3 1e4", sweep.word()))
        );
        // The DC polarity and AC phasor are independent properties of one source.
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
fn nondividing_and_descending_dc_ranges_keep_every_requested_sample() {
    for (from, to, step, expected) in [
        ("0", "1", "0.3", vec![0.0, 0.3, 0.6, 0.9, 1.0]),
        ("1", "0", "-0.3", vec![1.0, 0.7, 0.4, 0.1, 0.0]),
    ] {
        let output = export(
            &circuit(),
            &StockExportAnalyses {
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
            },
        )
        .unwrap();
        let directive = output.analysis.dc_transfer.unwrap();
        assert!(directive.starts_with(".DC DEVICE V1 LIST "));
        let values = directive
            .split_whitespace()
            .skip(4)
            .map(|word| word.parse::<f64>().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(values.len(), expected.len());
        for (value, expected) in values.iter().zip(expected) {
            assert!((value - expected).abs() < 1e-12);
        }
    }
}

#[test]
fn nested_sweeps_use_explicit_outer_device_lists_and_exact_logarithmic_point_counts() {
    let sheet = with_second_source();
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
        let output = export(
            &sheet,
            &StockExportAnalyses {
                dc_transfer: Some(dc_sweep::Request {
                    main: main_range(),
                    nested: Some(nested),
                }),
                ..Default::default()
            },
        )
        .unwrap();
        let directive = output.analysis.dc_transfer.unwrap();
        let (main, outer) = directive.split_once(" SWEEP DEVICE V2 LIST ").unwrap();
        assert_eq!(main, ".DC DEVICE V1 LIST 1e1 5e0 0e0");
        let values = outer
            .split_whitespace()
            .map(|word| word.parse::<f64>().unwrap())
            .collect::<Vec<_>>();
        assert_eq!(values.len(), expected.len());
        for (value, expected) in values.iter().zip(expected) {
            assert!((value / expected - 1.0).abs() < 1e-12);
        }
    }
}

#[test]
fn long_lists_use_continuation_lines_and_multiple_selected_analyses_are_retained() {
    let requests = StockExportAnalyses {
        dc_transfer: Some(dc_sweep::Request {
            main: DcSweepRange {
                source: "V1".into(),
                from: "0".into(),
                to: "20".into(),
                step: "1".into(),
            },
            nested: None,
        }),
        transient: Some(Analysis::Transient {
            step: "1u".into(),
            stop: "1m".into(),
            start: "0".into(),
        }),
        ac_transfer: Some(Analysis::Ac {
            sweep: Sweep::Linear,
            points: 3,
            from: "1".into(),
            to: "100".into(),
        }),
    };
    let output = export(&circuit(), &requests).unwrap();
    let directive = output.analysis.dc_transfer.as_ref().unwrap();
    assert!(directive.contains("\n+ "));
    let values = directive
        .split_whitespace()
        .skip(4)
        .filter(|word| *word != "+")
        .map(|word| word.parse::<f64>().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(values, (0..=20).map(f64::from).collect::<Vec<_>>());
    let mut selection = AnalysisSelection::default();
    for kind in [
        AnalysisKind::DcTransfer,
        AnalysisKind::AcTransfer,
        AnalysisKind::Transient,
    ] {
        selection.set(kind, true);
    }
    let text = assemble_netlist(SpiceTarget::Simetrix, selection, &output);
    assert_eq!(text.lines().nth(1), Some("*#SIMETRIX"));
    for directive in [".DC DEVICE", ".AC LIN", ".TRAN"] {
        assert!(text.contains(directive));
    }
}

#[test]
fn unsupported_circuits_and_invalid_or_excessive_requests_are_refused_by_name() {
    let mut sheet = circuit();
    let id = sheet.document().parts()[0].id;
    sheet.set_value(id, "PULSE(0 1 0 1n 1n 1m 2m)");
    assert!(
        export(&sheet, &StockExportAnalyses::default())
            .unwrap_err()
            .contains("V1")
    );
    let mut request = dc_sweep::Request {
        main: main_range(),
        nested: Some(dc_sweep::NestedSweep::Linear(DcSweepRange {
            source: "missing".into(),
            from: "1".into(),
            to: "2".into(),
            step: "1".into(),
        })),
    };
    let requests = |request| StockExportAnalyses {
        dc_transfer: Some(request),
        ..Default::default()
    };
    assert!(
        export(&circuit(), &requests(request.clone()))
            .unwrap_err()
            .contains("missing")
    );
    request.main = DcSweepRange {
        source: "V1".into(),
        from: "0".into(),
        to: "1000".into(),
        step: "1".into(),
    };
    request.nested = Some(dc_sweep::NestedSweep::Logarithmic(
        dc_sweep::LogarithmicRange {
            source: "V2".into(),
            from: "1".into(),
            to: "100".into(),
            points: 1001,
        },
    ));
    assert!(
        export(&with_second_source(), &requests(request))
            .unwrap_err()
            .contains("combined sweep")
    );
}
