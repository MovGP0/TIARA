#![allow(
    clippy::float_cmp,
    reason = "Expected scalar and grid values are exact integers"
)]

use super::*;

fn export(sheet: &Sheet, requests: &StockExportAnalyses) -> Result<GeneratedNetlist, String> {
    StockCircuitExporter.generate(
        SpiceTarget::LtSpice,
        MacroMode::Reference,
        sheet.document(),
        requests,
        &"Stock circuit".into(),
    )
}

#[test]
fn stock_components_preserve_pins_values_and_ideal_inductor_resistance() {
    let sheet = circuit();
    let original = sheet.document().clone();
    let output = export(&sheet, &StockExportAnalyses::default()).unwrap();
    assert!(StockCircuitExporter::supports(SpiceTarget::LtSpice));
    for ((line, label), expected) in output
        .statements
        .iter()
        .zip(["V1", "R1", "C1", "L1"])
        .zip([10.0_f64, 2000.0, 100e-9, 1e-3])
    {
        let tokens = line.split_whitespace().collect::<Vec<_>>();
        assert_eq!(&tokens[..3], [label, "1", "0"]);
        assert!(tokens[3].contains('e'));
        assert!((tokens[3].parse::<f64>().unwrap() - expected).abs() <= expected.abs() * 1e-12);
        assert_eq!(
            &tokens[4..],
            if label == "L1" { &["Rser=0"][..] } else { &[] }
        );
    }
    let text = assemble_netlist(SpiceTarget::LtSpice, AnalysisSelection::default(), &output);
    assert!(text.starts_with("Stock circuit (LTSpice format)\n"));
    assert!(text.ends_with("\n.END\n"));
    assert!(!text.contains(".LIB"));
    assert!(sheet.document().same_contents(&original));
}

#[test]
fn transient_preserves_save_start_maximum_step_and_zero_storage() {
    let sheet = circuit();
    for initial_state in [
        TransientInitialState::OperatingPoint,
        TransientInitialState::Zero,
    ] {
        let requests = StockExportAnalyses {
            transient: Some(Analysis::TransientConfigured {
                max_step: None,
                integration: None,
                step: "1u / 10".into(),
                stop: "10u".into(),
                start: "1u".into(),
                initial_state,
            }),
            ..Default::default()
        };
        let output = export(&sheet, &requests).unwrap();
        let tokens = output
            .analysis
            .transient
            .as_ref()
            .unwrap()
            .split_whitespace()
            .collect::<Vec<_>>();
        assert_eq!(tokens[0], ".TRAN");
        for (token, expected) in tokens[1..5]
            .iter()
            .zip([1e-6 / 10.0, 10e-6, 1e-6, 1e-6 / 10.0])
        {
            assert!((token.parse::<f64>().unwrap() - expected).abs() < expected * 1e-12);
        }
        let zero = initial_state == TransientInitialState::Zero;
        assert_eq!(tokens.get(5).copied(), zero.then_some("UIC"));
        assert!(
            !output
                .analysis
                .transient
                .as_ref()
                .unwrap()
                .contains("SKIPBP")
        );
        for line in &output.statements[2..] {
            assert_eq!(line.contains("IC=0"), zero);
        }
        assert!(!output.statements[0].contains(" AC"));
        assert!(output.statements[3].contains("Rser=0"));
    }
}

#[test]
fn ac_scales_keep_their_point_counts_and_explicit_source_excitation() {
    for sweep in [Sweep::Linear, Sweep::Decade, Sweep::Octave] {
        let requests = StockExportAnalyses {
            ac_transfer: Some(Analysis::Ac {
                sweep,
                points: 17,
                from: "1k".into(),
                to: "10k".into(),
            }),
            ..Default::default()
        };
        let output = export(&circuit(), &requests).unwrap();
        assert_eq!(output.statements[0], "V1 1 0 1e1 AC=1e1");
        assert_eq!(
            output.analysis.ac_transfer,
            Some(format!(".AC {} 17 1e3 1e4", sweep.word()))
        );
        assert!(output.analysis.transient.is_none() && output.analysis.dc_transfer.is_none());
    }
}

#[test]
fn negative_ac_sources_keep_the_signed_amplitude_and_canonical_current_direction() {
    let mut sheet = circuit();
    let voltage = sheet.document().parts()[0].id;
    sheet.set_value(voltage, "-10");
    let requests = StockExportAnalyses {
        ac_transfer: Some(Analysis::Ac {
            sweep: Sweep::Linear,
            points: 2,
            from: "1".into(),
            to: "2".into(),
        }),
        ..Default::default()
    };
    let output = export(&sheet, &requests).unwrap();
    assert_eq!(output.statements[0], "V1 1 0 -1e1 AC=-1e1");
    let dc = output.statements[0]
        .split_whitespace()
        .nth(3)
        .unwrap()
        .parse::<f64>()
        .unwrap();
    let ac = output.statements[0]
        .split_once(" AC=")
        .unwrap()
        .1
        .parse::<f64>()
        .unwrap();
    assert_eq!(dc, -10.0);
    assert_eq!(ac, dc);
    assert!(
        StockCircuitExporter
            .generate(
                SpiceTarget::PSpice,
                MacroMode::Reference,
                sheet.document(),
                &requests,
                &"PSpice".into()
            )
            .unwrap_err()
            .contains("negative AC")
    );
}

#[test]
fn descending_nested_dc_sweeps_preserve_signed_increments() {
    let mut sheet = circuit();
    sheet.place_pinned_with_value("V", Point::new(30, 3), pins("V"), "1");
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
    let output = export(&sheet, &requests).unwrap();
    assert_eq!(
        output.analysis.dc_transfer.as_deref(),
        Some(".DC V1 1e1 0e0 -5e0 V2 3e0 1e0 -1e0")
    );
    assert_eq!(
        dc_sweep::linear_values(10.0, 0.0, -5.0).unwrap(),
        [10.0, 5.0, 0.0]
    );
    assert_eq!(
        dc_sweep::linear_values(3.0, 1.0, -1.0).unwrap(),
        [3.0, 2.0, 1.0]
    );
    assert!(!output.statements[0].contains("AC"));
}

#[test]
fn nondividing_dc_steps_are_refused_instead_of_dropping_the_requested_endpoint() {
    let requests = StockExportAnalyses {
        dc_transfer: Some(dc_sweep::Request {
            main: DcSweepRange {
                source: "V1".into(),
                from: "0".into(),
                to: "1".into(),
                step: "0.3".into(),
            },
            nested: None,
        }),
        ..Default::default()
    };
    let error = export(&circuit(), &requests).unwrap_err();
    assert!(
        error.contains("LTSpice") && error.contains("divides"),
        "{error}"
    );
    assert!(convert(&circuit(), &requests).is_ok());
}

#[test]
fn multiple_active_analyses_are_refused_instead_of_ignored() {
    let requests = StockExportAnalyses {
        transient: Some(Analysis::Transient {
            step: "1n".into(),
            stop: "1u".into(),
            start: "0".into(),
        }),
        ac_transfer: Some(Analysis::Ac {
            sweep: Sweep::Linear,
            points: 2,
            from: "1".into(),
            to: "2".into(),
        }),
        ..Default::default()
    };
    assert!(
        export(&circuit(), &requests)
            .unwrap_err()
            .contains("one selected analysis")
    );
    assert!(convert(&circuit(), &requests).is_ok());
}
