use super::*;
use crate::schematic_document::{Pin, Point, Rotation, Sheet, WireKind};
use crate::spice_export::{
    AnalysisKind, AnalysisSelection, ExportContext, ExportJob, FileWriter, ProgressReporter,
    SpiceExportError, SpiceExporter, assemble_netlist,
};
use crate::spice_netlist::Sweep;

fn pins(kind: &str) -> Vec<Pin> {
    draft_symbols::definition(kind)
        .unwrap()
        .pins
        .iter()
        .map(|pin| Pin::new(&pin.name, Point::new(pin.x, pin.y)))
        .collect()
}

fn circuit() -> Sheet {
    let mut sheet = Sheet::default();
    sheet.place_pinned_with_value("V", Point::new(0, 3), pins("V"), "10");
    sheet.place_pinned("GND", Point::new(0, 6), pins("GND"));
    for (index, kind, value) in [(0, "R", "1k * 2"), (1, "C", "100n"), (2, "L", "1m")] {
        let y = index * 10;
        sheet.place_pinned_with_value(kind, Point::new(10, y), pins(kind), value);
        sheet.draw_wire(Point::new(0, 0), Point::new(7, y), WireKind::Wire);
        sheet.draw_wire(Point::new(0, 6), Point::new(13, y), WireKind::Wire);
    }
    sheet
}

fn convert(sheet: &Sheet, requests: &StockExportAnalyses) -> Result<GeneratedNetlist, String> {
    StockCircuitExporter.generate(
        SpiceTarget::Tina,
        MacroMode::Reference,
        sheet.document(),
        requests,
        &"Stock circuit".into(),
    )
}

#[test]
fn ac_export_preserves_native_macro_dc_source_excitation() {
    let requests = StockExportAnalyses {
        ac_transfer: Some(Analysis::Ac {
            sweep: Sweep::Decade,
            points: 10,
            from: "1".into(),
            to: "1k".into(),
        }),
        ..Default::default()
    };
    let sources = ["VXM3_VS1 1 0 DC 5e0 AC 0", "IXM3_IS1 1 0 DC 1e-3 AC 0"];
    for target in [SpiceTarget::Tina, SpiceTarget::LtSpice, SpiceTarget::Xyce] {
        let mut lines = sources.map(str::to_owned);
        decorate_statements(&requests, target, &mut lines).unwrap();
        assert_eq!(lines, sources);
    }
}

#[test]
fn power_markers_bind_a_divider_for_dc_and_export_without_extra_cards() {
    let mut sheet = Sheet::default();
    let place = |sheet: &mut Sheet, kind: &str, x, y, value: &str| {
        sheet.place_pinned_with_value(kind, Point::new(x, y), pins(kind), value)
    };
    place(&mut sheet, "V", 0, 3, "10");
    place(&mut sheet, "PowerPositive", 0, 0, "+V");
    let ground = place(&mut sheet, "GND", 0, 6, "");
    place(&mut sheet, "R", 10, 0, "1k");
    place(&mut sheet, "R", 20, 0, "1k");
    place(&mut sheet, "PowerRail", 7, 0, "+V");
    let reference = place(&mut sheet, "SignalGround", 23, 0, "GND");
    let midpoint = Point::new(13, 0);
    sheet.draw_wire(midpoint, Point::new(17, 0), WireKind::Wire);
    let doc = sheet.document();
    let deck = spice_netlist::of(doc, "Supply");
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    assert_eq!(deck.lines.len(), 3);
    let middle = spice_netlist::node_at(doc, midpoint).unwrap();
    let table = crate::dc_solver::operating_point(&deck).unwrap();
    let actual = table.column(&format!("V({middle})")).unwrap()[0];
    assert!((actual - 10.0 / 2.0).abs() < 1e-9);
    let output = convert(&sheet, &StockExportAnalyses::default()).unwrap();
    assert_eq!(output.statements.len(), deck.lines.len());
    for (export, original) in output.statements.iter().zip(&deck.lines) {
        assert!(
            export
                .split_whitespace()
                .take(3)
                .eq(original.split_whitespace().take(3))
        );
    }
    sheet.set_value(ground, "AGND");
    sheet.set_value(reference, "DGND");
    assert!(
        convert(&sheet, &StockExportAnalyses::default())
            .unwrap_err()
            .contains("connected GND")
    );
}

#[test]
fn spice_command_data_is_refused_instead_of_omitted_by_stock_export() {
    use crate::schematic_document::SpiceTextAction;
    use crate::spice_commands::{CommandRow, PROCESSING_UNSUPPORTED};
    let mut sheet = circuit();
    sheet
        .edit_spice_commands(
            &[CommandRow {
                command: ".TEMP".into(),
                value: "25".into(),
            }],
            None,
            SpiceTextAction::Accept,
        )
        .unwrap();
    for target in [
        SpiceTarget::Tina,
        SpiceTarget::PSpice,
        SpiceTarget::LtSpice,
        SpiceTarget::Simetrix,
        SpiceTarget::Simplis,
        SpiceTarget::Xyce,
    ] {
        assert_eq!(
            StockCircuitExporter
                .generate(
                    target,
                    MacroMode::Reference,
                    sheet.document(),
                    &StockExportAnalyses::default(),
                    &"Stored commands".into()
                )
                .unwrap_err(),
            PROCESSING_UNSUPPORTED
        );
    }
    assert_eq!(
        StockCircuitExporter.validate(sheet.document()).unwrap_err(),
        PROCESSING_UNSUPPORTED
    );
}

#[test]
fn stock_values_and_connections_are_written_without_changing_the_document() {
    let sheet = circuit();
    let original = sheet.document().clone();
    let generated = convert(&sheet, &StockExportAnalyses::default()).unwrap();
    assert_eq!(
        generated
            .statements
            .iter()
            .map(|line| line.split_whitespace().take(3).collect::<Vec<_>>())
            .collect::<Vec<_>>(),
        [
            vec!["V1", "1", "0"],
            vec!["R1", "1", "0"],
            vec!["C1", "1", "0"],
            vec!["L1", "1", "0"]
        ]
    );
    // Check values independently of the decimal spelling used by f64.
    for (line, expected) in generated
        .statements
        .iter()
        .zip([10.0, 1000.0 * 2.0, 100e-9, 1e-3])
    {
        let value = line
            .split_whitespace()
            .nth(3)
            .unwrap()
            .parse::<f64>()
            .unwrap();
        assert!((value - expected).abs() <= expected.abs() * 1e-12);
    }
    assert!(generated.libraries.is_empty());
    assert_eq!(generated.scope, super::super::ExportScope::Circuit);
    assert!(sheet.document().same_contents(&original));
    assert_eq!(generated.analysis, AnalysisDirectives::default());
}

#[test]
fn canonical_pin_order_preserves_rotated_source_polarity_even_if_saved_pins_are_reversed() {
    let mut sheet = Sheet::default();
    let mut source_pins = pins("V");
    source_pins.reverse();
    let source = sheet.place_with_pins(
        "V",
        Point::new(0, 0),
        Rotation::Quarter,
        true,
        "Vtest",
        source_pins,
    );
    sheet.set_value(source, "5");
    let places = sheet.document().parts()[0].pin_places();
    let positive = places.iter().find(|(name, _)| *name == "+").unwrap().1;
    let negative = places.iter().find(|(name, _)| *name == "-").unwrap().1;
    sheet.draw_wire(positive, positive.moved(0, 8), WireKind::Wire);
    sheet.draw_wire(negative, negative.moved(0, -8), WireKind::Wire);
    sheet.place_pinned("GND", negative, pins("GND"));
    assert_eq!(
        convert(&sheet, &StockExportAnalyses::default())
            .unwrap()
            .statements,
        ["Vtest 1 0 5"]
    );
}

#[test]
fn selected_integration_is_preserved_or_refused_by_name_for_every_target() {
    use TransientIntegrationMethod::{Gear, Trapezoidal};
    let sheet = circuit();
    let mut selected = AnalysisSelection::default();
    selected.set(AnalysisKind::Transient, true);
    for target in SpiceTarget::ALL {
        for (method, keyword) in [(Trapezoidal, "TRAP"), (Gear, "GEAR")] {
            for order in 1..=method.maximum_order() {
                let choice = TransientIntegration { method, order };
                let requests = StockExportAnalyses {
                    transient: Some(Analysis::TransientConfigured {
                        max_step: None,
                        integration: Some(choice),
                        step: "1u".into(),
                        stop: "10u".into(),
                        start: "0".into(),
                        initial_state: TransientInitialState::OperatingPoint,
                    }),
                    ..StockExportAnalyses::default()
                };
                let result = StockCircuitExporter.generate(
                    target,
                    MacroMode::Reference,
                    sheet.document(),
                    &requests,
                    &"Test".into(),
                );
                let expected = match target {
                    SpiceTarget::Xyce if order <= 2 => {
                        let method = if order == 1 { "TRAP" } else { keyword };
                        format!(".OPTIONS TIMEINT METHOD={method} MAXORD={order}")
                    }
                    SpiceTarget::LtSpice if order == 2 => format!(".OPTIONS METHOD={keyword}"),
                    SpiceTarget::Simetrix => format!(".OPTIONS METHOD={keyword} ORDER={order}"),
                    _ => {
                        let message = result.unwrap_err();
                        assert!(message.contains(&choice.to_string()), "{message}");
                        assert!(message.contains(&target.to_string()), "{message}");
                        continue;
                    }
                };
                let generated = result.unwrap();
                let deck = target.writer().checked(selected, &generated).unwrap();
                assert_eq!(deck.lines().filter(|line| *line == expected).count(), 1);
                assert!(deck.contains(".TRAN "));
                assert!(
                    !assemble_netlist(target, AnalysisSelection::default(), &generated)
                        .contains("METHOD=")
                );
            }
        }
    }
}

#[test]
fn selected_analysis_directives_use_normalized_numbers_and_preserve_source_excitation() {
    let sheet = circuit();
    let mut requests = StockExportAnalyses {
        transient: Some(Analysis::TransientConfigured {
            max_step: None,
            integration: None,
            step: "1u / 10".into(),
            stop: "10u".into(),
            start: "1u".into(),
            initial_state: TransientInitialState::Zero,
        }),
        dc_transfer: Some(dc_sweep::Request {
            main: DcSweepRange {
                source: "v1".into(),
                from: "0".into(),
                to: "10".into(),
                step: "2 + 3".into(),
            },
            nested: None,
        }),
        ac_transfer: Some(Analysis::Ac {
            sweep: Sweep::Decade,
            points: 10,
            from: "1k".into(),
            to: "10k".into(),
        }),
    };
    let generated = convert(&sheet, &requests).unwrap();
    assert_eq!(
        generated.analysis.dc_transfer.as_deref(),
        Some(".DC LIN V1 0 10 5")
    );
    assert_eq!(
        generated.analysis.ac_transfer.as_deref(),
        Some(".AC DEC 10 1000 10000")
    );
    let transient: Vec<_> = generated
        .analysis
        .transient
        .as_ref()
        .unwrap()
        .split_whitespace()
        .collect();
    assert_eq!(transient[0], ".TRAN");
    assert!((transient[1].parse::<f64>().unwrap() - 1e-6 / 10.0).abs() < 1e-20);
    assert!((transient[2].parse::<f64>().unwrap() - 10e-6).abs() < 1e-18);
    assert_eq!(transient.last(), Some(&"UIC"));
    let Some(Analysis::TransientConfigured { integration, .. }) = &mut requests.transient else {
        panic!("Expected configured transient");
    };
    *integration = Some(TransientIntegration {
        method: TransientIntegrationMethod::Trapezoidal,
        order: 2,
    });
    let error = convert(&sheet, &requests).unwrap_err();
    assert!(error.contains("Trapezoidal integration order 2"), "{error}");
    assert_eq!(generated.statements[0], "V1 1 0 10 AC 10");
    let netlist = spice_netlist::Netlist {
        lines: generated.statements.clone(),
        ..Default::default()
    };
    let response = crate::ac_solver::ac_sweep(&netlist, Sweep::Linear, 2, 1000.0, 2000.0).unwrap();
    assert!(response.rows.iter().all(|row| (row[1] - 10.0).abs() < 1e-9));
    let mut selected = AnalysisSelection::default();
    selected.set(AnalysisKind::AcTransfer, true);
    let text = assemble_netlist(SpiceTarget::Tina, selected, &generated);
    assert!(text.contains("\n.AC DEC 10 1000 10000\n"));
    assert!(!text.contains(".DC"));
    assert!(!text.contains(".TRAN"));
}

#[test]
fn macros_are_refused_for_every_target_instead_of_aliased() {
    let mut sheet = circuit();
    let part = sheet.document().parts()[2].id;
    assert!(sheet.set_macro_body(part, circuit().document().clone()));
    for target in SpiceTarget::ALL {
        for mode in [MacroMode::Reference, MacroMode::Content] {
            let error = StockCircuitExporter
                .generate(
                    target,
                    mode,
                    sheet.document(),
                    &StockExportAnalyses::default(),
                    &"Circuit".into(),
                )
                .unwrap_err();
            assert!(error.contains("R1: macro"));
        }
    }
}

#[path = "pspice_tests.rs"]
mod pspice;

#[path = "ltspice_tests.rs"]
mod ltspice;

#[path = "simetrix_tests.rs"]
mod simetrix;

#[path = "xyce_tests.rs"]
mod xyce;

#[path = "simplis_tests.rs"]
mod simplis;

#[test]
fn labels_values_connectivity_ground_buses_and_unknown_terminals_are_checked() {
    for (label, value) in [
        ("Cwrong", "1k"),
        ("R1\n.END", "1k"),
        ("", "1k"),
        ("Rvalid", "1k\n.END"),
        ("Rvalid", "0"),
        ("Rvalid", "-1"),
        ("Rvalid", "1e999"),
    ] {
        let mut sheet = circuit();
        let resistor = sheet.document().parts()[2].id;
        sheet.set_properties(resistor, label.into(), value.into());
        assert!(
            convert(&sheet, &StockExportAnalyses::default()).is_err(),
            "{label} / {value}"
        );
    }
    let mut sheet = circuit();
    sheet.place_pinned_with_value("R", Point::new(50, 50), pins("R"), "1k");
    assert!(
        convert(&sheet, &StockExportAnalyses::default())
            .unwrap_err()
            .contains("R2 pin 1 joins nothing")
    );
    let mut sheet = circuit();
    sheet.place_pinned_with_value(
        "R",
        Point::new(10, 0),
        vec![Pin::new("1", Point::default())],
        "1k",
    );
    assert!(
        convert(&sheet, &StockExportAnalyses::default())
            .unwrap_err()
            .contains("terminal mapping")
    );
    let mut sheet = circuit();
    sheet.draw_wire(Point::new(0, 0), Point::new(7, 0), WireKind::Bus);
    assert!(
        convert(&sheet, &StockExportAnalyses::default())
            .unwrap_err()
            .contains("Bus")
    );
    let mut sheet = circuit();
    let ground = sheet.document().parts()[1].id;
    sheet.select(ground, false);
    sheet.hide_or_reconnect_selection();
    assert!(
        convert(&sheet, &StockExportAnalyses::default())
            .unwrap_err()
            .contains("connected GND")
    );
}

#[test]
fn duplicate_labels_are_unique_but_invalid_and_unsupported_parts_still_block_export() {
    let mut sheet = circuit();
    let duplicate = sheet.place_pinned_with_value("R", Point::new(10, 0), pins("R"), "1k");
    sheet.rename(duplicate, "r1");
    let net = convert(&sheet, &StockExportAnalyses::default()).unwrap();
    assert_eq!(net.statements[1], "R1 1 0 2000");
    assert_eq!(net.statements[4], "r1_2 1 0 1000");
    for label in ["C1", "R1\n.END", "R1;"] {
        sheet.rename(duplicate, label);
        assert!(
            convert(&sheet, &StockExportAnalyses::default())
                .unwrap_err()
                .contains("unique SPICE label")
        );
    }
    sheet.select(duplicate, false);
    sheet.hide_or_reconnect_selection();
    let unknown = sheet.place_pinned("Comparator", Point::new(20, 20), Vec::new());
    assert!(
        convert(&sheet, &StockExportAnalyses::default())
            .unwrap_err()
            .contains("Comparator")
    );
    sheet.select(unknown, false);
    sheet.hide_or_reconnect_selection();
    assert_eq!(
        convert(&sheet, &StockExportAnalyses::default())
            .unwrap()
            .statements
            .len(),
        4
    );
}

#[test]
fn duplicate_source_sweeps_and_printed_currents_use_the_exported_identifiers() {
    // Two sources driving opposite ends of a divider. Neither duplicate is
    // interchangeable with the first device bearing the same caption.
    let mut sheet = Sheet::default();
    sheet.place_pinned_with_value("V", Point::new(0, 3), pins("V"), "10");
    let source = sheet.place_pinned_with_value("V", Point::new(24, 3), pins("V"), "2");
    sheet.place_pinned_with_value("R", Point::new(6, 0), pins("R"), "1k");
    let load = sheet.place_pinned_with_value("R", Point::new(18, 0), pins("R"), "3k");
    sheet.place_pinned("GND", Point::new(0, 6), pins("GND"));
    for (a, b, y) in [(0, 3, 0), (9, 15, 0), (21, 24, 0), (0, 24, 6)] {
        sheet.draw_wire(Point::new(a, y), Point::new(b, y), WireKind::Wire);
    }
    sheet.rename(source, "v1");
    sheet.rename(load, "R1");
    let before = sheet.document().clone();
    let range = |name: &str| DcSweepRange {
        source: name.into(),
        from: "0".into(),
        to: "4".into(),
        step: "2".into(),
    };
    for target in SpiceTarget::ALL {
        let requests = StockExportAnalyses {
            dc_transfer: (target != SpiceTarget::Simplis).then(|| dc_sweep::Request {
                main: range("V1_2"),
                nested: Some(dc_sweep::NestedSweep::Linear(range("v1"))),
            }),
            ..Default::default()
        };
        let deck = StockCircuitExporter
            .generate(
                target,
                MacroMode::Reference,
                sheet.document(),
                &requests,
                &"Divider".into(),
            )
            .unwrap();
        let names: Vec<_> = deck
            .statements
            .iter()
            .map(|s| s.split_whitespace().next().unwrap())
            .collect();
        assert_eq!(names, ["V1", "v1_2", "R1", "R1_2"]);
        if target == SpiceTarget::Simplis {
            continue;
        }
        let directive = deck.analysis.dc_transfer.unwrap();
        let sources: Vec<_> = directive
            .split_whitespace()
            .filter(|s| s.starts_with(['V', 'v']) && !s.contains('('))
            .collect();
        assert_eq!(sources, ["v1_2", "V1"], "{directive}");
        if target == SpiceTarget::Xyce {
            assert!(directive.ends_with("I(V1) I(v1_2) I(R1) I(R1_2)"));
        }
    }
    assert_eq!(sheet.document(), &before);
}

#[test]
fn typed_requests_cannot_inject_statements_or_downgrade_logarithmic_dc() {
    let sheet = circuit();
    let main = DcSweepRange {
        source: "V1".into(),
        from: "0".into(),
        to: "10".into(),
        step: "5".into(),
    };
    let requests = StockExportAnalyses {
        dc_transfer: Some(dc_sweep::Request {
            main: main.clone(),
            nested: Some(dc_sweep::NestedSweep::Logarithmic(
                dc_sweep::LogarithmicRange {
                    source: "V2".into(),
                    from: "1".into(),
                    to: "10".into(),
                    points: 2,
                },
            )),
        }),
        ..Default::default()
    };
    assert!(
        convert(&sheet, &requests)
            .unwrap_err()
            .contains("Logarithmic nested DC")
    );
    for source in ["R1", "Vmissing", "V1\n.END"] {
        let requests = StockExportAnalyses {
            dc_transfer: Some(dc_sweep::Request {
                main: DcSweepRange {
                    source: source.into(),
                    ..main.clone()
                },
                nested: None,
            }),
            ..Default::default()
        };
        assert!(
            convert(&sheet, &requests)
                .unwrap_err()
                .contains("exported voltage source")
        );
    }
    for analysis in [
        Analysis::OperatingPoint,
        Analysis::Transient {
            step: "0".into(),
            stop: "1u".into(),
            start: "0".into(),
        },
        Analysis::Transient {
            step: "1n".into(),
            stop: "1u\n.END".into(),
            start: "0".into(),
        },
    ] {
        assert!(
            convert(
                &sheet,
                &StockExportAnalyses {
                    transient: Some(analysis),
                    ..Default::default()
                }
            )
            .is_err()
        );
    }
    assert!(
        StockCircuitExporter
            .generate(
                SpiceTarget::Tina,
                MacroMode::Reference,
                sheet.document(),
                &StockExportAnalyses::default(),
                &"Circuit\n.END".into(),
            )
            .is_err()
    );
}

#[test]
fn installed_and_native_identity_cannot_be_replaced_by_a_stock_name() {
    let sheet = circuit();
    let original = serde_json::to_value(sheet.document()).unwrap();
    let resistor = sheet.document().parts()[2].id.number();
    for field in ["registry", "catalogue", "native_classes"] {
        let mut value = original.clone();
        match field {
            "registry" => {
                value["parts"][2][field] = serde_json::json!({
                    "id": "installed-resistor", "name": "R", "code": 1,
                    "handler": "native", "library": "devices", "symbol": { "Drawn": "R" },
                    "designator": "R"
                });
            }
            "catalogue" => {
                value["parts"][2][field] = serde_json::json!({
                    "catalogue": "owned.tld", "name": "R", "maker": "Owned", "category": "Test",
                    "kind": "Subcircuit", "symbol": { "Drawn": "R" }, "model_pins": ["1", "2"]
                });
            }
            _ => value[field] = serde_json::json!([[resistor, 0x1234]]),
        }
        let document: Document = serde_json::from_value(value).unwrap();
        for target in SpiceTarget::ALL {
            let error = StockCircuitExporter
                .generate(
                    target,
                    MacroMode::Reference,
                    &document,
                    &StockExportAnalyses::default(),
                    &"Circuit".into(),
                )
                .unwrap_err();
            assert!(error.starts_with("R1:"));
            assert!(error.contains(if field == "native_classes" {
                "native class 0x1234"
            } else {
                "installed device/model"
            }));
        }
    }
}

#[test]
fn linear_nested_sources_and_negative_dc_values_keep_their_actual_meaning() {
    let mut sheet = circuit();
    let source = sheet.document().parts()[0].id;
    sheet.set_value(source, "-5");
    sheet.place_pinned_with_value("V", Point::new(30, 3), pins("V"), "1");
    sheet.draw_wire(Point::new(30, 0), Point::new(0, 0), WireKind::Wire);
    sheet.draw_wire(Point::new(30, 6), Point::new(0, 6), WireKind::Wire);
    let mut requests = StockExportAnalyses {
        dc_transfer: Some(dc_sweep::Request {
            main: DcSweepRange {
                source: "V1".into(),
                from: "0".into(),
                to: "10".into(),
                step: "5".into(),
            },
            nested: Some(dc_sweep::NestedSweep::Linear(DcSweepRange {
                source: "V2".into(),
                from: "1".into(),
                to: "3".into(),
                step: "1".into(),
            })),
        }),
        ..Default::default()
    };
    let generated = convert(&sheet, &requests).unwrap();
    assert_eq!(generated.statements[0], "V1 1 0 -5");
    assert_eq!(
        generated.analysis.dc_transfer.as_deref(),
        Some(".DC LIN V1 0 10 5 V2 1 3 1")
    );
    requests.ac_transfer = Some(Analysis::Ac {
        sweep: Sweep::Linear,
        points: 2,
        from: "1".into(),
        to: "2".into(),
    });
    assert!(
        convert(&sheet, &requests)
            .unwrap_err()
            .contains("V1: negative AC excitation")
    );
    requests.ac_transfer = Some(Analysis::OperatingPoint);
    assert!(
        convert(&sheet, &requests)
            .unwrap_err()
            .contains("wrong analysis type")
    );
    requests.ac_transfer = Some(Analysis::Ac {
        sweep: Sweep::Linear,
        points: 0,
        from: "1".into(),
        to: "2".into(),
    });
    assert!(
        convert(&sheet, &requests)
            .unwrap_err()
            .contains("1 through 100000 points")
    );
}

#[derive(Default)]
struct Output {
    writes: Vec<String>,
}

impl FileWriter for Output {
    fn write(&mut self, _: &std::path::Path, text: &str) -> Result<(), String> {
        self.writes.push(text.into());
        Ok(())
    }
}

#[derive(Default)]
struct Progress {
    events: Vec<&'static str>,
}

impl ProgressReporter for Progress {
    fn show(&mut self, _: &str) {
        self.events.push("show");
    }
    fn close(&mut self) {
        self.events.push("close");
    }
}

#[test]
fn real_converter_never_writes_on_validation_or_generation_failure() {
    let sheet = circuit();
    let mut writer = Output::default();
    let mut progress = Progress::default();
    let requests = StockExportAnalyses::default();
    let title = "Circuit".into();
    let mut job = ExportJob {
        output_path: std::path::Path::new("unused.cir"),
        target: SpiceTarget::Tina,
        analyses: AnalysisSelection::default(),
        macro_mode: MacroMode::Reference,
        context: ExportContext {
            graph: sheet.document(),
            analysis_state: &requests,
            export_object: &title,
        },
    };
    SpiceExporter::export(&job, &mut StockCircuitExporter, &mut writer, &mut progress).unwrap();
    assert_eq!(writer.writes.len(), 1);
    assert!(writer.writes[0].ends_with("\n.END\n"));
    job.target = SpiceTarget::Simplis;
    assert!(matches!(
        SpiceExporter::export(&job, &mut StockCircuitExporter, &mut writer, &mut progress),
        Err(SpiceExportError::Generation(_))
    ));
    assert_eq!(writer.writes.len(), 1);
    assert_eq!(progress.events, ["show", "close", "show", "close"]);
    let empty = Document::default();
    job.context.graph = &empty;
    assert!(matches!(
        SpiceExporter::export(&job, &mut StockCircuitExporter, &mut writer, &mut progress),
        Err(SpiceExportError::Validation(_))
    ));
    assert_eq!(writer.writes.len(), 1);
    assert_eq!(progress.events.len(), 4);
}

#[test]
fn content_expands_permuted_macro_pins_and_preserves_target_storage_rules() {
    use crate::schematic_document::Document;
    use tiara_circuit::macro_interface::{Interface, PinBinding, Source};
    let mut sheet = Sheet::default();
    sheet.place_pinned_with_value("V", Point::new(0, 3), pins("V"), "10");
    sheet.place_pinned("GND", Point::new(0, 6), pins("GND"));
    let body = Document::default()
        .with_macro_interface(Interface {
            name: "Filter".into(),
            source: Source::Spice {
                library: "never-open.lib".into(),
                model: "Filter".into(),
                defaults: String::new(),
                link: None,
                embedded: Some(
                    ".subckt Filter a b\nR1 a m 1k\nR2 m b 1k\nC3 m b 10n\n.ends".into(),
                ),
            },
            terminals: vec!["a".into(), "b".into()],
            pins: vec![
                PinBinding {
                    name: "RET".into(),
                    terminal: 1,
                },
                PinBinding {
                    name: "IN".into(),
                    terminal: 0,
                },
            ],
            layout: None,
            library: None,
            device: None,
        })
        .unwrap();
    let mut instances = Vec::new();
    for x in [10, 20] {
        let pins = vec![
            Pin::new("RET", Point::new(0, 6)),
            Pin::new("IN", Point::new(0, 0)),
        ];
        instances.push(
            sheet
                .place_macro(body.clone(), pins, Point::new(x, 0))
                .unwrap(),
        );
        for y in [0, 6] {
            sheet.draw_wire(Point::new(0, y), Point::new(x, y), WireKind::Wire);
        }
    }
    assert!(
        convert(&sheet, &StockExportAnalyses::default())
            .unwrap_err()
            .contains("Content")
    );
    for target in SpiceTarget::ALL {
        let net = StockCircuitExporter
            .generate(
                target,
                MacroMode::Content,
                sheet.document(),
                &StockExportAnalyses::default(),
                &"Filter".into(),
            )
            .unwrap();
        assert_eq!(net.statements.len(), 7);
        assert!(net.libraries.is_empty());
        for (id, cards) in instances.iter().zip(net.statements[1..].as_chunks::<3>().0) {
            let prefix = format!("XM{}_", id.number());
            let high: Vec<_> = cards[0].split_whitespace().collect();
            let low: Vec<_> = cards[1].split_whitespace().collect();
            assert_eq!(high[0], format!("R{prefix}R1"));
            assert_eq!(high[1], "1");
            assert!(high[2].starts_with(&prefix));
            assert_eq!(high[2], low[1]);
            assert_eq!(low[2], "0");
            if target == SpiceTarget::Simetrix {
                assert!(cards[2].ends_with(tiara_format_simetrix::IDEAL_CAPACITOR));
            }
            if target == SpiceTarget::Simplis {
                assert!(cards[2].contains("IC=5"), "{}", cards[2]);
            }
        }
    }
}
