use super::*;

fn pspice(sheet: &Sheet, requests: &StockExportAnalyses) -> Result<GeneratedNetlist, String> {
    StockCircuitExporter.generate(
        SpiceTarget::PSpice,
        MacroMode::Reference,
        sheet.document(),
        requests,
        &"Stock circuit".into(),
    )
}

#[test]
fn descending_nested_sweeps_use_positive_increments_without_changing_tina() {
    let mut sheet = circuit();
    sheet.place_pinned_with_value("V", Point::new(30, 3), pins("V"), "-1");
    sheet.draw_wire(Point::new(30, 0), Point::new(0, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(30, 6), Point::new(0, 6), WireKind::Wire);
    let requests = StockExportAnalyses {
        dc_transfer: Some(dc_sweep::Request {
            main: DcSweepRange {
                source: "v1".into(),
                from: "10".into(),
                to: "0".into(),
                step: "-5".into(),
            },
            nested: Some(dc_sweep::NestedSweep::Linear(DcSweepRange {
                source: "v2".into(),
                from: "3".into(),
                to: "1".into(),
                step: "-1".into(),
            })),
        }),
        ..Default::default()
    };
    let original = sheet.document().clone();
    let output = pspice(&sheet, &requests).unwrap();
    assert_eq!(
        output.analysis.dc_transfer.as_deref(),
        Some(".DC LIN V1 1e1 0e0 5e0 V2 3e0 1e0 1e0")
    );
    assert_eq!(
        convert(&sheet, &requests)
            .unwrap()
            .analysis
            .dc_transfer
            .as_deref(),
        Some(".DC LIN V1 10 0 -5 V2 3 1 -1")
    );
    assert!(sheet.document().same_contents(&original));
    let mut selected = AnalysisSelection::default();
    selected.set(AnalysisKind::DcTransfer, true);
    let text = assemble_netlist(SpiceTarget::PSpice, selected, &output);
    assert!(text.starts_with("Stock circuit (PSpice format)\n"));
    assert!(text.ends_with("\n.LIB\n\n.END\n"));
    assert!(!text.contains(".TRAN"));
}

#[test]
fn zero_initial_state_maps_to_explicit_storage_conditions_and_skipbp() {
    let sheet = circuit();
    let requests = StockExportAnalyses {
        transient: Some(Analysis::TransientConfigured {
            max_step: None,
            integration: None,
            step: "1n".into(),
            stop: "10u".into(),
            start: "1u".into(),
            initial_state: TransientInitialState::Zero,
        }),
        ac_transfer: Some(Analysis::Ac {
            sweep: Sweep::Linear,
            points: 2,
            from: "1k".into(),
            to: "2k".into(),
        }),
        ..Default::default()
    };
    let output = pspice(&sheet, &requests).unwrap();
    let tran: Vec<_> = output
        .analysis
        .transient
        .as_ref()
        .unwrap()
        .split_whitespace()
        .collect();
    assert_eq!(tran[0], ".TRAN");
    assert_eq!(tran[5], "SKIPBP");
    for (token, expected) in tran[1..5].iter().zip([1e-9, 10e-6, 1e-6, 1e-9]) {
        assert!((token.parse::<f64>().unwrap() - expected).abs() <= expected * 1e-12);
    }
    assert!(!output.analysis.transient.as_ref().unwrap().contains("UIC"));
    assert!(
        output.statements[2..]
            .iter()
            .all(|line| line.ends_with(" IC=0"))
    );
    assert!(!output.statements[1].contains("IC="));
    assert_eq!(output.statements[0], "V1 1 0 1e1 AC 1e1");
    assert_eq!(
        output.analysis.ac_transfer.as_deref(),
        Some(".AC LIN 2 1e3 2e3")
    );
    let normal = pspice(
        &sheet,
        &StockExportAnalyses {
            transient: Some(Analysis::Transient {
                step: "1n".into(),
                stop: "10u".into(),
                start: "0".into(),
            }),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        !normal
            .analysis
            .transient
            .as_ref()
            .unwrap()
            .contains("SKIPBP")
    );
    assert!(normal.statements.iter().all(|line| !line.contains("IC=")));
}

#[test]
fn scientific_values_keep_small_large_and_negative_numbers_without_truncation() {
    let mut sheet = circuit();
    for (index, value) in [(0, "-2.5"), (2, "1e200"), (3, "1e-200"), (4, "1e-308")] {
        sheet.set_value(sheet.document().parts()[index].id, value);
    }
    let resistor = sheet.document().parts()[2].id;
    let label = format!("R{}", "x".repeat(127));
    sheet.rename(resistor, &label);
    let output = pspice(&sheet, &StockExportAnalyses::default()).unwrap();
    assert!(output.statements[1].starts_with(&format!("{label} ")));
    for (line, expected) in output
        .statements
        .iter()
        .zip([-2.5_f64, 1e200, 1e-200, 1e-308])
    {
        let token = line.split_whitespace().nth(3).unwrap();
        assert!(token.len() < 32);
        assert_eq!(token.parse::<f64>().unwrap().to_bits(), expected.to_bits());
    }
    assert_eq!(output.statements.len(), 4);
    let requests = StockExportAnalyses {
        ac_transfer: Some(Analysis::Ac {
            sweep: Sweep::Linear,
            points: 2,
            from: "1".into(),
            to: "2".into(),
        }),
        ..Default::default()
    };
    assert!(
        pspice(&sheet, &requests)
            .unwrap_err()
            .contains("negative AC excitation")
    );
}

#[test]
fn inexact_endpoint_and_logarithmic_ranges_are_refused_before_writing() {
    let sheet = circuit();
    let title = "Circuit".into();
    for nested in [false, true] {
        let requests = StockExportAnalyses {
            dc_transfer: Some(dc_sweep::Request {
                main: DcSweepRange {
                    source: "V1".into(),
                    from: "0".into(),
                    to: "10".into(),
                    step: if nested { "5" } else { "3" }.into(),
                },
                nested: nested.then(|| {
                    dc_sweep::NestedSweep::Logarithmic(dc_sweep::LogarithmicRange {
                        source: "V2".into(),
                        from: "1".into(),
                        to: "10".into(),
                        points: 2,
                    })
                }),
            }),
            ..Default::default()
        };
        let mut progress = Progress::default();
        let mut writer = Output::default();
        let job = ExportJob {
            output_path: std::path::Path::new("unused.cir"),
            target: SpiceTarget::PSpice,
            analyses: AnalysisSelection::default(),
            macro_mode: MacroMode::Reference,
            context: ExportContext {
                graph: sheet.document(),
                analysis_state: &requests,
                export_object: &title,
            },
        };
        let error =
            SpiceExporter::export(&job, &mut StockCircuitExporter, &mut writer, &mut progress)
                .unwrap_err()
                .to_string();
        assert!(
            error.contains(if nested {
                "Logarithmic nested DC"
            } else {
                "increment that divides"
            }),
            "{error}"
        );
        assert!(writer.writes.is_empty());
        assert_eq!(progress.events, ["show", "close"]);
    }
}
