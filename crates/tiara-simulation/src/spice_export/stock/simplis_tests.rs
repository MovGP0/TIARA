use super::*;

fn terminal(sheet: &Sheet, label: &str, name: &str) -> Point {
    sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == label)
        .unwrap()
        .pin_places()
        .into_iter()
        .find(|(pin, _)| *pin == name)
        .unwrap()
        .1
}

fn rlc(reverse_inductor: bool) -> Sheet {
    let mut sheet = Sheet::default();
    // Put L before V so the DC auxiliary-source ordinal differs from V1.
    for (kind, value, at) in [
        ("L", "1m", Point::new(40, 0)),
        ("V", "10", Point::new(0, 3)),
        ("R", "2k", Point::new(20, 0)),
        ("R", "1k", Point::new(60, 0)),
        ("C", "100n", Point::new(60, 20)),
    ] {
        sheet.place_pinned_with_value(kind, at, pins(kind), value);
    }
    sheet.place_pinned("GND", Point::new(0, 40), pins("GND"));
    let (before, after) = if reverse_inductor {
        ("2", "1")
    } else {
        ("1", "2")
    };
    for (a, ap, b, bp) in [
        ("V1", "+", "R1", "1"),
        ("R1", "2", "L1", before),
        ("L1", after, "R2", "1"),
        ("R2", "1", "C1", "1"),
        ("R2", "2", "GND1", "0"),
        ("C1", "2", "GND1", "0"),
        ("V1", "-", "GND1", "0"),
    ] {
        let from = terminal(&sheet, a, ap);
        let to = terminal(&sheet, b, bp);
        sheet.draw_wire(from, to, WireKind::Wire);
    }
    sheet
}

fn request(initial_state: TransientInitialState) -> StockExportAnalyses {
    StockExportAnalyses {
        transient: Some(Analysis::TransientConfigured {
            max_step: None,
            integration: None,
            step: "(1m - 100u) / 1000".into(),
            stop: "1m".into(),
            start: "100u".into(),
            initial_state,
        }),
        ..Default::default()
    }
}

fn export(sheet: &Sheet, requests: &StockExportAnalyses) -> Result<GeneratedNetlist, String> {
    StockCircuitExporter.generate(
        SpiceTarget::Simplis,
        MacroMode::Reference,
        sheet.document(),
        requests,
        &"Stock circuit".into(),
    )
}

fn card<'a>(output: &'a GeneratedNetlist, name: &str) -> &'a str {
    output
        .statements
        .iter()
        .find(|line| line.split_whitespace().next() == Some(name))
        .unwrap()
}

fn initial(output: &GeneratedNetlist, name: &str) -> f64 {
    card(output, name)
        .split_whitespace()
        .find_map(|word| word.strip_prefix("IC="))
        .unwrap()
        .parse()
        .unwrap()
}

#[test]
fn stock_cards_use_dc_keywords_required_initial_values_and_a_comment_header() {
    let sheet = rlc(false);
    let before = sheet.document().clone();
    let output = export(&sheet, &StockExportAnalyses::default()).unwrap();
    assert!(StockCircuitExporter::supports(SpiceTarget::Simplis));
    let source = card(&output, "V1").split_whitespace().collect::<Vec<_>>();
    assert_eq!(source[3], "DC");
    assert!((source[4].parse::<f64>().unwrap() - 10.0).abs() < 1e-12);
    assert!((initial(&output, "C1") - 10.0 * 1000.0 / 3000.0).abs() < 1e-10);
    assert!((initial(&output, "L1") - 10.0 / 3000.0).abs() < 1e-12);
    for (name, value) in [("R1", 2000.0), ("R2", 1000.0), ("L1", 1e-3), ("C1", 100e-9)] {
        assert!(
            (card(&output, name)
                .split_whitespace()
                .nth(3)
                .unwrap()
                .parse::<f64>()
                .unwrap()
                / value
                - 1.0)
                .abs()
                < 1e-12
        );
    }
    let text = assemble_netlist(SpiceTarget::Simplis, AnalysisSelection::default(), &output);
    assert!(text.starts_with("* Stock circuit (Simplis format)\n"));
    for absent in [".TRAN", ".AC", ".DC", ".PRINT", "UIC", "Rser=", "ESR="] {
        assert!(!text.contains(absent));
    }
    assert!(text.ends_with("\n.END\n"));
    assert!(sheet.document().same_contents(&before));
}

#[test]
fn zero_initial_transient_uses_stop_save_and_exact_uniform_output_controls() {
    let output = export(&rlc(false), &request(TransientInitialState::Zero)).unwrap();
    assert!(initial(&output, "C1").abs() < 1e-12 && initial(&output, "L1").abs() < 1e-12);
    let directive = output.analysis.transient.unwrap();
    let lines = directive.lines().collect::<Vec<_>>();
    let words = lines[0].split_whitespace().collect::<Vec<_>>();
    assert_eq!(words.len(), 3);
    assert_eq!(words[0], ".TRAN");
    let stop = words[1].parse::<f64>().unwrap();
    let start = words[2].parse::<f64>().unwrap();
    assert!((stop - 1e-3).abs() < 1e-15 && (start - 100e-6).abs() < 1e-15);
    let options = lines[1].split_whitespace().collect::<Vec<_>>();
    assert_eq!(options[0], ".OPTIONS");
    let field = |name: &str| {
        options
            .iter()
            .find_map(|word| word.strip_prefix(name))
            .unwrap()
            .parse::<f64>()
            .unwrap()
    };
    assert!((field("PSP_START=") - start).abs() < 1e-15);
    assert!((field("PSP_END=") - stop).abs() < 1e-15);
    let count = options
        .iter()
        .find_map(|word| word.strip_prefix("PSP_NPT="))
        .unwrap()
        .parse::<u32>()
        .unwrap();
    assert_eq!(count, 1001);
    assert!(
        ((stop - start) / f64::from(count - 1) / ((1e-3 - 100e-6) / 1000.0) - 1.0).abs() < 1e-12
    );
    assert_eq!(lines[2], ".PRINT ALL");
    assert!(!directive.contains("UIC"));
}

#[test]
fn operating_point_initial_values_keep_capacitor_and_inductor_polarity_with_a_reversed_inductor() {
    for voltage in [10.0_f64, -10.0] {
        let mut sheet = rlc(true);
        let source = sheet
            .document()
            .parts()
            .iter()
            .find(|part| part.label == "V1")
            .unwrap()
            .id;
        sheet.set_value(source, voltage.to_string());
        let before = sheet.document().clone();
        let output = export(&sheet, &request(TransientInitialState::OperatingPoint)).unwrap();
        assert!((initial(&output, "C1") - voltage * 1000.0 / (2000.0 + 1000.0)).abs() < 1e-10);
        assert!((initial(&output, "L1") + voltage / (2000.0 + 1000.0)).abs() < 1e-12);
        assert!(sheet.document().same_contents(&before));
    }
}

#[test]
fn a_nonunique_or_inconsistent_operating_point_is_refused_instead_of_using_a_wire_resistance() {
    // The shared fixture puts a non-zero ideal voltage source across an ideal L.
    let error = export(&circuit(), &request(TransientInitialState::OperatingPoint)).unwrap_err();
    assert!(
        error.contains("SIMPLIS") && error.contains("initial conditions"),
        "{error}"
    );
    let zero = export(&circuit(), &request(TransientInitialState::Zero)).unwrap();
    assert!(initial(&zero, "L1").abs() < 1e-12);
    assert!(initial(&zero, "C1").abs() < 1e-12);
}

#[test]
fn dc_sweeps_and_ac_without_an_actual_pop_context_are_refused_instead_of_dropped() {
    for (requests, diagnostic) in [
        (
            StockExportAnalyses {
                dc_transfer: Some(dc_sweep::Request {
                    main: DcSweepRange {
                        source: "V1".into(),
                        from: "0".into(),
                        to: "1".into(),
                        step: "1".into(),
                    },
                    nested: None,
                }),
                ..Default::default()
            },
            "DC",
        ),
        (
            StockExportAnalyses {
                ac_transfer: Some(Analysis::Ac {
                    sweep: Sweep::Linear,
                    points: 3,
                    from: "1".into(),
                    to: "10".into(),
                }),
                ..Default::default()
            },
            "POP",
        ),
    ] {
        let error = export(&rlc(false), &requests).unwrap_err();
        assert!(
            error.contains("SIMPLIS") && error.contains(diagnostic),
            "{error}"
        );
    }
}

#[test]
fn output_intervals_must_divide_the_window_and_fit_the_documented_point_limit() {
    for (step, diagnostic) in [("0.3", "divide"), ("1n", "100000001")] {
        let requests = StockExportAnalyses {
            transient: Some(Analysis::Transient {
                step: step.into(),
                stop: "1".into(),
                start: "0".into(),
            }),
            ..Default::default()
        };
        let error = export(&rlc(false), &requests).unwrap_err();
        assert!(
            error.contains("SIMPLIS") && error.contains(diagnostic),
            "{error}"
        );
    }
    let requests = StockExportAnalyses {
        transient: Some(Analysis::Transient {
            step: "10n".into(),
            stop: "1".into(),
            start: "0".into(),
        }),
        ..Default::default()
    };
    assert!(
        export(&rlc(false), &requests)
            .unwrap()
            .analysis
            .transient
            .unwrap()
            .contains("PSP_NPT=100000001")
    );
}

#[test]
fn numeric_fields_use_explicit_exponent_signs_and_at_most_two_exponent_digits() {
    let mut sheet = rlc(false);
    let source = sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "V1")
        .unwrap()
        .id;
    for value in [1.25e100_f64, -1.25e-100, 2.5e99, 0.0] {
        sheet.set_value(source, format!("{value:e}"));
        let output = export(&sheet, &request(TransientInitialState::Zero)).unwrap();
        let token = card(&output, "V1").split_whitespace().nth(4).unwrap();
        let (_, exponent) = token.split_once('e').unwrap();
        assert!(exponent.starts_with('+') || exponent.starts_with('-'));
        assert!(exponent.len() <= 3);
        assert!(token.len() <= 80);
        let actual = token.parse::<f64>().unwrap();
        assert!((actual - value).abs() <= value.abs().mul_add(1e-12, f64::MIN_POSITIVE));
    }
}

#[test]
fn long_headers_are_comments_and_oversized_fields_are_refused_without_changing_the_source() {
    let sheet = rlc(false);
    let title = "Long circuit name ".repeat(12);
    let output = StockCircuitExporter
        .generate(
            SpiceTarget::Simplis,
            MacroMode::Reference,
            sheet.document(),
            &request(TransientInitialState::Zero),
            &title,
        )
        .unwrap();
    let text = assemble_netlist(
        SpiceTarget::Simplis,
        AnalysisSelection::transient_default(),
        &output,
    );
    assert!(text.lines().all(|line| line.len() <= 160));
    let heading = text
        .lines()
        .take_while(|line| line.starts_with("* "))
        .map(|line| line.strip_prefix("* ").unwrap())
        .collect::<String>();
    assert_eq!(heading, format!("{title} (Simplis format)"));
    let mut document = serde_json::to_value(sheet.document()).unwrap();
    document["parts"][1]["label"] = format!("V{}", "A".repeat(80)).into();
    let document = serde_json::from_value(document).unwrap();
    let error = StockCircuitExporter
        .generate(
            SpiceTarget::Simplis,
            MacroMode::Reference,
            &document,
            &request(TransientInitialState::Zero),
            &"Field limit".into(),
        )
        .unwrap_err();
    assert!(error.contains("80"), "{error}");
}

#[test]
fn long_device_and_option_lines_continue_between_complete_fields() {
    let sheet = rlc(false);
    let mut document = serde_json::to_value(sheet.document()).unwrap();
    let name = format!("V{}", "A".repeat(79));
    document["parts"][1]["label"] = name.clone().into();
    document["parts"][1]["value"] = "1.25e170".into();
    let document = serde_json::from_value(document).unwrap();
    let requests = StockExportAnalyses {
        transient: Some(Analysis::TransientConfigured {
            max_step: None,
            integration: None,
            step: "(2e-155 - 1e-155) / 1000".into(),
            stop: "2e-155".into(),
            start: "1e-155".into(),
            initial_state: TransientInitialState::Zero,
        }),
        ..Default::default()
    };
    let output = StockCircuitExporter
        .generate(
            SpiceTarget::Simplis,
            MacroMode::Reference,
            &document,
            &requests,
            &"Continuation".into(),
        )
        .unwrap();
    let source = card(&output, &name);
    assert!(source.contains("\n+ "));
    let fields = source
        .split_whitespace()
        .filter(|field| *field != "+")
        .collect::<Vec<_>>();
    assert_eq!(fields[0], name);
    assert!((fields[4].parse::<f64>().unwrap() / 1.25e170 - 1.0).abs() < 1e-12);
    let transient = output.analysis.transient.as_ref().unwrap();
    assert!(transient.contains("\n+ "));
    let text = assemble_netlist(
        SpiceTarget::Simplis,
        AnalysisSelection::transient_default(),
        &output,
    );
    assert!(text.lines().all(|line| line.len() <= 160));
    assert!(text.split_whitespace().all(|field| field.len() <= 80));
}
