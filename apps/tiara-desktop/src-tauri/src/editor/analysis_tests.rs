#[path = "ac_formula_tests.rs"]
mod ac_formulas;

#[path = "analysis_grid_tests.rs"]
mod grid;

#[cfg(feature = "ipc-tests")]
#[path = "analysis_ipc_tests.rs"]
mod ipc;

use super::*;
use crate::Edit;
use tiara_circuit::schematic_document::{Pin, Point};
use tiara_simulation::analysis_request::{AcDiagram, Spacing, StartingPoint, SweepSettings};

fn run(editor: &mut Editor, request: AnalysisRequest) -> Result<AnalysisRun, String> {
    let prepared = editor.prepare_analysis(request)?;
    let result = prepared.execute()?;
    editor.finish_analysis(&prepared, result)
}

fn native_example(relative: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("TIARA_TEST_FIXTURES"))
        .to_path_buf()
        .join(relative)
}

#[test]
fn wiki_help_is_available_on_new_circuits_without_an_installed_viewer() -> Result<(), String> {
    let mut editor = Editor::default();
    assert!(editor.analysis_status().help_available);
    assert!(editor.open_materials().help_available);
    let noise =
        serde_json::to_value(editor.open_noise_analysis()?).map_err(|why| why.to_string())?;
    assert_eq!(noise["helpAvailable"], true);
    Ok(())
}

#[test]
fn installed_catalogue_diode_can_run_from_the_tauri_schematic() -> Result<(), String> {
    use tiara_circuit::{device_catalogue::Catalogue, symbol_library::SymbolLibrary};

    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from)
    else {
        return Ok(());
    };
    if Simulator::found().is_none() {
        return Ok(());
    }
    let catalogue = Catalogue::read_installation(&installation);
    let entry = catalogue
        .find("MBRM120L")
        .ok_or("Missing installed diode")?;
    let mut editor = Editor {
        symbols: SymbolLibrary::at(Some(installation)),
        ..Editor::default()
    };
    let placed = editor.place_model(entry, Point::default())?;
    assert!(placed.can_solve_draft_nodal);
    let diode = placed.parts.last().ok_or("Missing placed diode")?;
    let mut terminals = BTreeMap::new();
    for pin in &diode.pins {
        let (dx, dy) = pin.facing.step();
        let far = pin.offset.moved(3 * i32::from(dx), 3 * i32::from(dy));
        editor
            .sheet
            .draw_wire(pin.offset, far, crate::editor::WireKind::Wire);
        terminals.insert(pin.name.as_str(), far);
    }
    let anode = terminals["A"];
    let cathode = terminals["C"];
    let supply = Point::new(100, 100);
    editor
        .sheet
        .draw_wire(supply, supply.moved(3, 0), crate::editor::WireKind::Wire);
    editor.sheet.place("GND", cathode);
    for (kind, positive, negative, value) in
        [("V", supply, cathode, "1"), ("R", supply, anode, "1k")]
    {
        editor.sheet.place_pinned_with_value(
            kind,
            Point::default(),
            vec![Pin::new("1", positive), Pin::new("2", negative)],
            value,
        );
    }
    let output =
        spice_netlist::node_at(editor.sheet.document(), anode).ok_or("Missing diode node")?;
    let result = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    assert_eq!(result.engine, "External simulator");
    let value = |name: &str| {
        result
            .table
            .columns
            .iter()
            .position(|column| column == name)
            .and_then(|index| result.table.rows.first()?.get(index))
            .copied()
    };
    let voltage = value(&format!("V({output})")).ok_or("Missing anode voltage")?;
    let supply_current = value("I(V1)").ok_or("Missing supply current")?;
    assert!((0.0..1.0).contains(&voltage));
    assert!((supply_current + (1.0 - voltage) / 1000.0).abs() < 1e-10);
    Ok(())
}

fn meter_point(
    editor: &Editor,
    result_id: String,
    kind: &str,
) -> Result<super::super::NodalProbeTarget, String> {
    let meter = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.kind == kind)
        .ok_or_else(|| format!("Missing {kind}"))?;
    Ok(super::super::NodalProbeTarget {
        result_id,
        at: meter.at,
        wire: None,
        part: Some(meter.id),
    })
}

fn meter_json(
    editor: &Editor,
    target: &super::super::NodalProbeTarget,
) -> Result<serde_json::Value, String> {
    let reading = editor
        .probe_nodal_voltage(target)?
        .ok_or("Missing meter reading")?;
    serde_json::to_value(reading).map_err(|why| why.to_string())
}

fn reading_value(reading: &serde_json::Value, field: &str) -> Result<f64, String> {
    reading[field]
        .as_f64()
        .ok_or_else(|| format!("Missing meter field {field}"))
}

fn mixed_ac_circuit() -> Result<Editor, String> {
    use crate::editor::WireKind;
    use std::f64::consts::FRAC_1_SQRT_2;

    let mut editor = Editor::default();
    let snapshot = editor.example();
    let source = snapshot
        .parts
        .iter()
        .find(|part| part.kind == "V")
        .ok_or("Missing source")?;
    editor.sheet.set_value(
        source.id,
        format!("DC 0 AC {} 0 SIN(0 3 1k 0 0 90)", 3.0 * FRAC_1_SQRT_2),
    );
    for (from, to) in [
        (Point::new(44, 26), Point::new(44, 36)),
        (Point::new(31, 12), Point::new(44, 12)),
    ] {
        let wire = snapshot
            .wires
            .iter()
            .find(|wire| wire.from == from && wire.to == to)
            .ok_or("Missing divider wire")?;
        editor.sheet.select(wire.id, false);
        editor.sheet.delete_selection();
    }
    editor.sheet.place_pinned_with_value(
        "V",
        Point::new(47, 26),
        vec![
            Pin::new("+", Point::new(0, 0)),
            Pin::new("-", Point::new(0, 10)),
        ],
        format!("DC 0 AC {} -90 SIN(0 4 1k)", 4.0 * FRAC_1_SQRT_2),
    );
    editor
        .sheet
        .draw_wire(Point::new(44, 26), Point::new(47, 26), WireKind::Wire);
    editor
        .sheet
        .draw_wire(Point::new(44, 36), Point::new(47, 36), WireKind::Wire);
    editor.sheet.place_pinned(
        "Ammeter",
        Point::new(33, 12),
        vec![
            Pin::new("+", Point::new(0, 0)),
            Pin::new("-", Point::new(2, 0)),
        ],
    );
    editor
        .sheet
        .draw_wire(Point::new(31, 12), Point::new(33, 12), WireKind::Wire);
    editor
        .sheet
        .draw_wire(Point::new(35, 12), Point::new(44, 12), WireKind::Wire);
    Ok(editor)
}

#[test]
fn ac_base_function_rotates_mixed_source_nodal_and_meter_phasors() -> Result<(), String> {
    use std::f64::consts::FRAC_1_SQRT_2;
    let mut editor = mixed_ac_circuit()?;
    let output = Point::new(44, 20);
    let node =
        spice_netlist::node_at(editor.sheet.document(), output).ok_or("Missing divider output")?;
    let runs = [
        (
            AcBaseFunction::Cosine,
            AnalysisRequest::AcNodal {
                frequency: "1k".into(),
            },
            [1.5, -2.0],
            [0.0015, 0.002],
        ),
        (
            AcBaseFunction::Sine,
            AnalysisRequest::Repeat,
            [2.0, 1.5],
            [-0.002, 0.0015],
        ),
    ];
    for (basis, request, [vr, vi], [ir, ii]) in runs {
        let prepared = editor
            .prepare_analysis(request)?
            .with_ac_base_function(basis);
        let result = editor.finish_analysis(&prepared, prepared.execute()?)?;
        assert!(result.summary.contains(&format!("{} basis", basis.name())));
        let phase_column = result
            .table
            .columns
            .iter()
            .position(|name| name == &format!("P({node})"))
            .ok_or("Missing nodal phase column")?;
        let node_reading = meter_json(
            &editor,
            &super::super::NodalProbeTarget {
                result_id: result.id.clone(),
                at: output,
                wire: None,
                part: None,
            },
        )?;
        let meter = meter_json(
            &editor,
            &meter_point(&editor, result.id.clone(), "Ammeter")?,
        )?;
        for (reading, real, imaginary, rms) in [
            (&node_reading, vr, vi, 2.5 * FRAC_1_SQRT_2),
            (&meter, ir, ii, 0.0025 * FRAC_1_SQRT_2),
        ] {
            assert_eq!(reading["basis"], basis.name());
            assert!(reading["relativePhase"].is_null());
            assert!((reading_value(reading, "rms")? - rms).abs() < 1e-12);
            assert!((reading_value(reading, "real")? - real).abs() < 1e-11);
            assert!((reading_value(reading, "imaginary")? - imaginary).abs() < 1e-11);
            assert!(
                (reading_value(reading, "phase")? - imaginary.atan2(real).to_degrees()).abs()
                    < 1e-9
            );
        }
        assert!((result.table.rows[0][phase_column] - vi.atan2(vr).to_degrees()).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn ac_base_function_leaves_the_mixed_time_waveform_identical() -> Result<(), String> {
    let mut editor = mixed_ac_circuit()?;
    let node = spice_netlist::node_at(editor.sheet.document(), Point::new(44, 20))
        .ok_or("Missing divider output")?;
    let request = AnalysisRequest::Transient {
        settings: TransientSettings {
            end_display: "1m".into(),
            ..TransientSettings::default()
        },
    };
    let cosine = editor
        .prepare_analysis(request.clone())?
        .with_ac_base_function(AcBaseFunction::Cosine)
        .execute()?;
    let sine = editor
        .prepare_analysis(request)?
        .with_ac_base_function(AcBaseFunction::Sine)
        .execute()?;
    assert_eq!(sine.table.columns, cosine.table.columns);
    assert_eq!(sine.table.rows, cosine.table.rows);
    let output = sine
        .table
        .columns
        .iter()
        .position(|name| name == &format!("V({node})"))
        .ok_or("No transient divider output")?;
    for row in sine.table.rows.iter().skip(1) {
        let angle = std::f64::consts::TAU * 1000.0 * row[0];
        let (sine, cosine) = angle.sin_cos();
        let expected = 1.5_f64.mul_add(cosine, 2.0 * sine);
        assert!((row[output] - expected).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn draft_ohmmeter_reads_a_floating_resistor_then_distinguishes_short_and_open() -> Result<(), String>
{
    use crate::editor::WireKind;

    let mut editor = Editor::default();
    let resistor = editor.sheet.place_pinned_with_value(
        "R",
        Point::new(10, 10),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(4, 0)),
        ],
        "1k",
    );
    editor.sheet.place_pinned(
        "Ohmmeter",
        Point::new(10, 14),
        vec![
            Pin::new("+", Point::new(0, 0)),
            Pin::new("-", Point::new(4, 0)),
        ],
    );
    editor
        .sheet
        .draw_wire(Point::new(10, 10), Point::new(10, 14), WireKind::Wire);
    editor
        .sheet
        .draw_wire(Point::new(14, 10), Point::new(14, 14), WireKind::Wire);
    let original = editor.sheet.project_document();
    let prepared = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let no_voltages = prepared.execute_with_fallback(|_, _| Ok(Table::default()))?;
    assert_eq!(no_voltages.engine, "Built-in impedance solver");
    let dc = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    assert!(dc.summary.contains("Node voltages are unavailable"));
    assert!(dc.table.columns.is_empty() && dc.table.rows.is_empty());
    let mut target = meter_point(&editor, dc.id, "Ohmmeter")?;
    let reading = meter_json(&editor, &target)?;
    assert_eq!(reading["kind"], "impedance");
    assert!(reading["frequency"].is_null());
    assert!((reading_value(&reading["impedance"], "real")? - 1000.0).abs() < 1e-9);
    assert!(editor.sheet.project_document().same_contents(&original));

    editor.sheet.set_value(resistor, "0");
    assert!(editor.probe_nodal_voltage(&target).is_err());
    target.result_id = run(&mut editor, AnalysisRequest::Repeat)?.id;
    let short = meter_json(&editor, &target)?;
    assert!(reading_value(&short["impedance"], "real")?.abs() < 1e-12);
    assert!(short["admittance"].is_null());
    editor.sheet.select(resistor, false);
    editor.sheet.delete_selection();
    target.result_id = run(&mut editor, AnalysisRequest::Repeat)?.id;
    let open = meter_json(&editor, &target)?;
    assert!(open["impedance"].is_null());
    assert!(reading_value(&open["admittance"], "real")?.abs() < 1e-12);
    let request = AnalysisRequest::AcNodal {
        frequency: "2k".into(),
    };
    let prepared = editor.prepare_analysis(request.clone())?;
    let no_ac_voltages = prepared.execute_with_fallback(|_, _| {
        Ok(Table {
            columns: vec!["frequency".into()],
            rows: vec![vec![2000.0]],
        })
    })?;
    assert_eq!(no_ac_voltages.engine, "Built-in impedance solver");
    let ac = run(&mut editor, request)?;
    assert_eq!(ac.table.columns, ["frequency"]);
    target.result_id = ac.id;
    let open = meter_json(&editor, &target)?;
    assert!(open["impedance"].is_null());
    assert!((reading_value(&open, "frequency")? - 2000.0).abs() < 1e-12);
    Ok(())
}

#[test]
fn impedance_meter_is_open_at_dc_while_ohmmeter_reads_resistance() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    for (x, kind) in [(56, "ImpedanceMeter"), (68, "Ohmmeter")] {
        editor.sheet.place_pinned_with_value(
            kind,
            Point::new(x, 20),
            vec![
                Pin::new("+", Point::default()),
                Pin::new("-", Point::new(0, 16)),
            ],
            "1k",
        );
        for y in [20, 36] {
            editor.sheet.draw_wire(
                Point::new(x - 12, y),
                Point::new(x, y),
                crate::editor::WireKind::Wire,
            );
        }
    }
    let before = editor.sheet.project_document();
    let dc = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let ac_only = meter_point(&editor, dc.id.clone(), "ImpedanceMeter")?;
    assert!(meter_json(&editor, &ac_only).is_err_and(|e| e.contains("open at DC")));
    let resistance = meter_json(&editor, &meter_point(&editor, dc.id, "Ohmmeter")?)?;
    assert!((reading_value(&resistance["impedance"], "real")? - 500.0).abs() < 1e-9);
    let ac = run(
        &mut editor,
        AnalysisRequest::AcNodal {
            frequency: "120".into(),
        },
    )?;
    for kind in ["ImpedanceMeter", "Ohmmeter"] {
        let value = meter_json(&editor, &meter_point(&editor, ac.id.clone(), kind)?)?;
        assert!((reading_value(&value, "frequency")? - 120.0).abs() < 1e-9);
        assert!((reading_value(&value["impedance"], "real")? - 500.0).abs() < 1e-9);
    }
    assert!(editor.sheet.project_document().same_contents(&before));
    Ok(())
}

#[test]
fn installed_impedance_meter_measures_the_draft_divider_without_loading_it() -> Result<(), String> {
    use tiara_circuit::{component_registry, symbol_library::SymbolLibrary};

    let Some(installation) = std::env::var_os("TIARA_TINA_HOME").map(std::path::PathBuf::from)
    else {
        return Ok(());
    };
    let registry =
        component_registry::Registry::read(&installation.join(component_registry::REGISTRY_FILE));
    let entry = registry
        .groups()
        .iter()
        .flat_map(|group| &group.entries)
        .find(|entry| entry.code == 98 && entry.handler == "TImpedanceMeter")
        .ok_or("Missing installed impedance meter")?;
    let mut editor = Editor {
        symbols: SymbolLibrary::at(Some(installation)),
        ..Editor::default()
    };
    editor.example();
    let installed = editor.place_component(entry, Point::new(72, 22))?;
    assert!(installed.can_solve_draft_nodal);
    let meter = installed.parts.last().ok_or("Missing placed meter")?;
    let places = meter.pin_places();
    let [(_, positive), (_, negative)] = places.as_slice() else {
        return Err("Missing installed meter terminals".into());
    };
    editor
        .sheet
        .draw_wire(Point::new(44, 20), *positive, crate::editor::WireKind::Wire);
    editor
        .sheet
        .draw_wire(Point::new(44, 36), *negative, crate::editor::WireKind::Wire);
    let before = editor.sheet.project_document();
    let dc = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let target = super::super::NodalProbeTarget {
        result_id: dc.id,
        at: meter.at,
        wire: None,
        part: Some(meter.id),
    };
    assert!(meter_json(&editor, &target).is_err_and(|e| e.contains("open at DC")));
    let ac = run(
        &mut editor,
        AnalysisRequest::AcNodal {
            frequency: "1k".into(),
        },
    )?;
    let reading = meter_json(
        &editor,
        &super::super::NodalProbeTarget {
            result_id: ac.id.clone(),
            at: meter.at,
            wire: None,
            part: Some(meter.id),
        },
    )?;
    assert!((reading_value(&reading["impedance"], "real")? - 500.0).abs() < 1e-9);
    assert!((reading_value(&reading["admittance"], "real")? - 1.0 / 500.0).abs() < 1e-12);
    let node = meter_json(
        &editor,
        &super::super::NodalProbeTarget {
            result_id: ac.id,
            at: Point::new(44, 20),
            wire: None,
            part: None,
        },
    )?;
    assert!((reading_value(&node, "rms")? - 5.0).abs() < 1e-10);
    assert!(editor.sheet.project_document().same_contents(&before));
    Ok(())
}

#[test]
fn native_impedance_meter_uses_the_nodal_frequency_and_recognizes_both_record_classes()
-> Result<(), String> {
    let mut editor = Editor {
        symbols: crate::editor::measurement_symbols::symbols(),
        ..Editor::default()
    };
    editor.open(&native_example("measurements/series.tsc"))?;
    assert!(
        spice_netlist::checked_impedance_ports(editor.sheet.document())?
            .iter()
            .any(|(_, port)| port.supports_dc)
    );
    // An explicit AC Nodal request is independent of the interactive test setting.
    let meter_id = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "ZM1")
        .unwrap()
        .id;
    editor.sheet.set_value(meter_id, "50");
    let before = editor.sheet.project_document();
    let ac = run(
        &mut editor,
        AnalysisRequest::AcNodal {
            frequency: "1k".into(),
        },
    )?;
    let reading = meter_json(&editor, &meter_point(&editor, ac.id, "ImpedanceMeter")?)?;
    let angular = std::f64::consts::TAU * 1000.0;
    let reactance = angular.mul_add(6e-3, -(1.0 / (angular * 22e-9)));
    assert!((reading_value(&reading, "frequency")? - 1000.0).abs() < 1e-8);
    assert!((reading_value(&reading["impedance"], "imaginary")? - reactance).abs() < 1e-7);
    assert!(
        (reading_value(&reading["admittance"], "imaginary")? + reactance.recip()).abs() < 1e-12
    );
    assert!((reading_value(&reading["impedance"], "phase")? + 90.0).abs() < 1e-8);
    let prepared = editor
        .prepare_analysis(AnalysisRequest::Repeat)?
        .with_ac_base_function(AcBaseFunction::Sine);
    let repeated = editor.finish_analysis(&prepared, prepared.execute()?)?;
    assert_eq!(
        meter_json(
            &editor,
            &meter_point(&editor, repeated.id, "ImpedanceMeter")?
        )?,
        reading
    );
    assert!(editor.sheet.project_document().same_contents(&before));

    let native = editor.open(&native_example("measurements/ac.tsc"))?;
    let document = editor.sheet.document();
    let meter = native
        .parts
        .iter()
        .find(|part| document.native_component_class(part.id) == Some(0x0263))
        .ok_or("Missing native 0x0263 meter")?;
    assert_eq!(meter.kind, "ImpedanceMeter");
    assert_eq!(meter.pins.len(), 2);
    assert!(matches!(
        spice_netlist::meter_at(document, meter.id),
        Some(Ok(spice_netlist::MeterBinding::Impedance(port))) if !port.supports_dc
    ));
    // The coupled inductor should be the only unsupported class.
    let deck = spice_netlist::of(document, "Input impedance of a coupled inductor");
    assert!(
        deck.wanting
            .iter()
            .any(|why| why.contains("are not supported"))
    );
    assert!(deck.wanting.iter().all(|why| !why.contains("class 0x0263")));
    Ok(())
}

#[test]
fn draft_nodal_voltmeter_subtracts_the_terminal_phasors_with_polarity() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    editor.sheet.place_pinned(
        "Voltmeter",
        Point::new(60, 20),
        vec![
            Pin::new("+", Point::new(0, 0)),
            Pin::new("-", Point::new(0, 10)),
        ],
    );
    editor.sheet.draw_wire(
        Point::new(44, 20),
        Point::new(60, 20),
        crate::editor::WireKind::Wire,
    );
    editor.sheet.draw_wire(
        Point::new(12, 12),
        Point::new(60, 30),
        crate::editor::WireKind::Wire,
    );
    editor.sheet.place_pinned_with_value(
        "C",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 6)),
        ],
        "1u",
    );
    let dc = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let mut target = meter_point(&editor, dc.id, "Voltmeter")?;
    let reading = meter_json(&editor, &target)?;
    assert_eq!(reading["kind"], "dcMeter");
    assert_eq!(reading["unit"], "V");
    assert!((reading_value(&reading, "value")? + 5.0).abs() < 1e-10);

    let ac = run(
        &mut editor,
        AnalysisRequest::AcNodal {
            frequency: "1k".into(),
        },
    )?;
    assert!(editor.probe_nodal_voltage(&target).is_err());
    target.result_id = ac.id;
    let reading = meter_json(&editor, &target)?;
    let omega_tau = std::f64::consts::TAU * 1000.0 * 500.0 * 1e-6;
    let real_rms = 5.0 / omega_tau.mul_add(omega_tau, 1.0) - 10.0;
    let imaginary_rms = -5.0 * omega_tau / omega_tau.mul_add(omega_tau, 1.0);
    assert_eq!(reading["kind"], "acMeter");
    assert_eq!(reading["unit"], "V");
    assert!(
        real_rms
            .mul_add(-std::f64::consts::SQRT_2, reading_value(&reading, "real")?)
            .abs()
            < 1e-10
    );
    assert!(
        imaginary_rms
            .mul_add(
                -std::f64::consts::SQRT_2,
                reading_value(&reading, "imaginary")?
            )
            .abs()
            < 1e-10
    );
    assert!(
        (reading_value(&reading, "phase")? - imaginary_rms.atan2(real_rms).to_degrees()).abs()
            < 1e-10
    );
    Ok(())
}

#[test]
fn draft_nodal_ammeter_keeps_series_current_polarity_and_names_missing_samples()
-> Result<(), String> {
    use crate::editor::WireKind;

    let mut editor = Editor::default();
    let snapshot = editor.example();
    let replaced = snapshot
        .wires
        .iter()
        .find(|wire| wire.from == Point::new(12, 12) && wire.to == Point::new(25, 12))
        .ok_or("Missing drive wire")?;
    editor.sheet.select(replaced.id, false);
    editor.sheet.delete_selection();
    editor.sheet.place_pinned(
        "Ammeter",
        Point::new(20, 12),
        vec![
            Pin::new("-", Point::new(0, 0)),
            Pin::new("+", Point::new(2, 0)),
        ],
    );
    editor
        .sheet
        .draw_wire(Point::new(12, 12), Point::new(20, 12), WireKind::Wire);
    editor
        .sheet
        .draw_wire(Point::new(22, 12), Point::new(25, 12), WireKind::Wire);
    editor.sheet.place_pinned_with_value(
        "C",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 6)),
        ],
        "1u",
    );
    let dc = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let mut target = meter_point(&editor, dc.id, "Ammeter")?;
    let reading = meter_json(&editor, &target)?;
    assert_eq!(reading["unit"], "A");
    assert!((reading_value(&reading, "value")? + 10.0 / 2000.0).abs() < 1e-12);

    let frequency = 1.0 / (std::f64::consts::TAU * 1000.0 * 1e-6);
    let prepared = editor.prepare_analysis(AnalysisRequest::AcNodal {
        frequency: frequency.to_string(),
    })?;
    let mut result = prepared.execute()?;
    let published = editor.finish_analysis(&prepared, result.clone())?;
    target.result_id = published.id;
    let reading = meter_json(&editor, &target)?;
    // At omega*R2*C = 1, total series impedance is 1500 - j500 ohms.
    let impedance_squared = 1500.0_f64.mul_add(1500.0, 500.0 * 500.0);
    let real = -10.0 * 1500.0 / impedance_squared;
    let imaginary = -10.0 * 500.0 / impedance_squared;
    assert_eq!(reading["kind"], "acMeter");
    assert_eq!(reading["unit"], "A");
    assert!((reading_value(&reading, "rms")? - real.hypot(imaginary)).abs() < 1e-12);
    assert!((reading_value(&reading, "phase")? - imaginary.atan2(real).to_degrees()).abs() < 1e-10);
    result.id = next_result_id();
    result.nodal.currents.clear();
    target.result_id = editor.finish_analysis(&prepared, result)?.id;
    assert!(
        editor
            .probe_nodal_voltage(&target)
            .unwrap_err()
            .contains("no current for meter")
    );
    let source = snapshot
        .parts
        .iter()
        .find(|part| part.kind == "V")
        .ok_or("Missing source")?;
    editor.sheet.set_value(source.id, "0");
    target.result_id = run(&mut editor, AnalysisRequest::OperatingPoint)?.id;
    let reading = meter_json(&editor, &target)?;
    assert!(reading_value(&reading, "value")?.abs() < 1e-12);
    Ok(())
}

mod meter_fixture {
    include!(concat!(env!("TIARA_TEST_FIXTURES"), "/meters/symbols.rs"));
}

fn meter_editor() -> Editor {
    Editor {
        symbols: meter_fixture::symbols(),
        ..Editor::default()
    }
}

#[test]
fn native_nodal_meter_reads_floating_voltage() -> Result<(), String> {
    let mut editor = meter_editor();
    let snapshot = editor.open(&native_example("analog/rc.tsc"))?;
    let meter = snapshot
        .parts
        .iter()
        .find(|part| part.label == "ROut")
        .ok_or("Missing floating meter")?;
    let dc = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let mut target = super::super::NodalProbeTarget {
        result_id: dc.id,
        at: meter.at,
        wire: None,
        part: Some(meter.id),
    };
    let reading = meter_json(&editor, &target)?;
    assert!((reading_value(&reading, "value")?).abs() < 1e-12);
    let ac = run(
        &mut editor,
        AnalysisRequest::AcNodal {
            frequency: "200".into(),
        },
    )?;
    target.result_id = ac.id;
    let reading = meter_json(&editor, &target)?;
    let omega_tau = std::f64::consts::TAU * 200.0 * 1000.0 * 1e-6;
    assert_eq!(reading["meter"], "ROut");
    assert!((reading_value(&reading, "peak")? - omega_tau / 1.0_f64.hypot(omega_tau)).abs() < 1e-8);
    assert!(
        (reading_value(&reading, "phase")? - (90.0 - omega_tau.atan().to_degrees())).abs() < 1e-7
    );

    Ok(())
}

#[test]
fn native_nodal_meters_read_current_and_complex_power() -> Result<(), String> {
    let mut editor = meter_editor();
    editor.open(&native_example("meters/divider.tsc"))?;
    let dc = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let reading = meter_json(&editor, &meter_point(&editor, dc.id, "Ammeter")?)?;
    let branch = 0.03 * 10_000.0 / (10_000.0 + 20_000.0);
    assert_eq!(reading["unit"], "A");
    assert!((reading_value(&reading, "value")? - branch).abs() < 1e-10);

    editor.open(&native_example("meters/dc-power.tsc"))?;
    let dc = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let reading = meter_json(&editor, &meter_point(&editor, dc.id, "PowerMeter")?)?;
    assert_eq!(reading["unit"], "W");
    let watts = 2.0_f64.powi(2) * 2000.0;
    assert!((reading_value(&reading, "value")? - watts).abs() < 1e-8);

    let power = editor.open(&native_example("meters/ac-power.tsc"))?;
    // The sample senses the inductor alone. Move the positive sense lead to
    // the generator so the expected power includes both series elements.
    let sense = Point::new(47, 20);
    let lead = power
        .wires
        .iter()
        .find(|wire| wire.from == sense || wire.to == sense)
        .ok_or("Missing positive sense lead")?;
    editor.sheet.select(lead.id, false);
    editor.sheet.delete_selection();
    let request = AnalysisRequest::AcNodal {
        frequency: "1k".into(),
    };
    let missing_sense = run(&mut editor, request.clone())?;
    assert!(
        editor
            .probe_nodal_voltage(&meter_point(&editor, missing_sense.id, "PowerMeter")?)
            .unwrap_err()
            .contains("terminals 1 and 2")
    );
    editor
        .sheet
        .draw_wire(Point::new(39, 20), sense, crate::editor::WireKind::Wire);
    let ac = run(&mut editor, request)?;
    let reading = meter_json(&editor, &meter_point(&editor, ac.id, "PowerMeter")?)?;
    let resistance: f64 = 1000.0;
    let reactance = std::f64::consts::TAU * 1000.0;
    let impedance = resistance.hypot(reactance);
    let apparent = 0.5 / impedance;
    let watts = apparent * resistance / impedance;
    let vars = apparent * reactance / impedance;
    assert_eq!(reading["kind"], "acPower");
    assert!((reading_value(&reading, "watts")? - watts).abs() < 1e-10);
    assert!((reading_value(&reading, "vars")? - vars).abs() < 1e-10);
    assert!((reading_value(&reading, "voltAmperes")? - apparent).abs() < 1e-10);
    assert!((reading_value(&reading, "powerFactor")? - resistance / impedance).abs() < 1e-8);
    assert!(
        (reading_value(&reading, "phase")? - reactance.atan2(resistance).to_degrees()).abs() < 1e-7
    );
    let prepared = editor
        .prepare_analysis(AnalysisRequest::Repeat)?
        .with_ac_base_function(AcBaseFunction::Sine);
    let repeated = editor.finish_analysis(&prepared, prepared.execute()?)?;
    let sine_reading = meter_json(&editor, &meter_point(&editor, repeated.id, "PowerMeter")?)?;
    for field in ["watts", "vars", "voltAmperes", "powerFactor", "phase"] {
        assert!(
            (reading_value(&sine_reading, field)? - reading_value(&reading, field)?).abs() < 1e-10
        );
    }
    Ok(())
}

#[test]
fn draft_dc_nodal_probe_reads_wires_and_ground_and_rejects_stale_results() -> Result<(), String> {
    use super::super::{NodalProbeTarget, NodalVoltageReading};

    let mut editor = Editor::default();
    let snapshot = editor.example();
    let output = snapshot
        .wires
        .iter()
        .find(|wire| wire.from == Point::new(31, 12))
        .ok_or("Missing output wire")?;
    let result = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let mut target = NodalProbeTarget {
        result_id: result.id.clone(),
        at: Point::new(37, 12),
        wire: Some(output.id),
        part: None,
    };
    assert_eq!(editor.snapshot().nodal_probe_page, Some(result.id));
    let Some(NodalVoltageReading::Dc { node, voltage }) = editor.probe_nodal_voltage(&target)?
    else {
        return Err("Missing divider voltage".into());
    };
    assert_eq!(node, "2");
    assert!((voltage - 5.0).abs() < 1e-10);
    target.wire = None;
    assert!(editor.probe_nodal_voltage(&target)?.is_none());
    target.at = Point::new(44, 36);
    assert!(matches!(
        editor.probe_nodal_voltage(&target)?,
        Some(NodalVoltageReading::Dc { node, voltage })
            if node == "0" && voltage == 0.0
    ));

    let source = snapshot
        .parts
        .iter()
        .find(|part| part.kind == "V")
        .ok_or("Missing voltage source")?;
    editor.edit(crate::Edit::Select {
        id: Some(source.id.number()),
    })?;
    assert!(editor.probe_nodal_voltage(&target)?.is_some());
    editor.edit(crate::Edit::Value {
        id: source.id.number(),
        value: "12".into(),
    })?;
    assert!(editor.snapshot().nodal_probe_page.is_none());
    assert!(
        editor
            .probe_nodal_voltage(&target)
            .unwrap_err()
            .contains("circuit or result changed")
    );
    let repeated = run(&mut editor, AnalysisRequest::Repeat)?;
    assert!(editor.probe_nodal_voltage(&target).is_err());
    target.result_id = repeated.id;
    target.at = Point::new(44, 20);
    assert!(matches!(
        editor.probe_nodal_voltage(&target)?,
        Some(NodalVoltageReading::Dc { voltage, .. }) if (voltage - 6.0).abs() < 1e-10
    ));
    editor.change_result_page(super::super::ResultPageAction::Clear)?;
    assert!(editor.probe_nodal_voltage(&target).is_err());
    Ok(())
}

#[test]
fn draft_ac_nodal_probe_reads_a_complex_rc_voltage_and_zero_ground() -> Result<(), String> {
    use super::super::{NodalProbeTarget, NodalVoltageReading};

    let mut editor = Editor::default();
    editor.example();
    editor.sheet.place_pinned_with_value(
        "C",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 6)),
        ],
        "1u",
    );
    let prepared = editor.prepare_analysis(AnalysisRequest::AcNodal {
        frequency: "1k".into(),
    })?;
    let result = editor
        .finish_analysis_pages(&prepared, prepared.execute_pages()?)?
        .ok_or("Missing AC result")?;
    let mut target = NodalProbeTarget {
        result_id: result.id,
        at: Point::new(44, 20),
        wire: None,
        part: None,
    };
    let Some(NodalVoltageReading::Ac { node, reading }) = editor.probe_nodal_voltage(&target)?
    else {
        return Err("Missing complex voltage".into());
    };
    let omega_tau = std::f64::consts::TAU * 1000.0 * 500.0 * 1e-6;
    let magnitude = 5.0 / 1.0_f64.hypot(omega_tau);
    let real_peak = 5.0 * std::f64::consts::SQRT_2 / omega_tau.mul_add(omega_tau, 1.0);
    assert_eq!(node, "2");
    let reference = reading.reference.ok_or("Missing source reference")?;
    let phase = reading.phase.ok_or("Missing voltage phase")?;
    assert!(reference.starts_with('V'));
    assert!((reading.frequency - 1000.0).abs() < 1e-12);
    assert!((reading.rms - magnitude).abs() < 1e-10);
    assert!(
        magnitude
            .mul_add(-std::f64::consts::SQRT_2, reading.peak)
            .abs()
            < 1e-10
    );
    assert!((reading.real - real_peak).abs() < 1e-10);
    assert!(real_peak.mul_add(omega_tau, reading.imaginary).abs() < 1e-10);
    assert!((phase + omega_tau.atan().to_degrees()).abs() < 1e-10);
    target.at = Point::new(44, 36);
    assert!(matches!(
        editor.probe_nodal_voltage(&target)?,
        Some(NodalVoltageReading::Ac { node, reading })
            if node == "0" && reading.rms == 0.0 && reading.peak == 0.0 && reading.phase.is_none()
    ));
    Ok(())
}

#[test]
fn newly_placed_native_grounds_reference_the_divider_after_save_and_reopen() -> Result<(), String> {
    let mut editor = Editor::default();
    let opened = editor.open(&native_example("analog/divider.tsc"))?;
    let grounds: Vec<_> = opened
        .parts
        .iter()
        .filter(|part| part.kind == "GND")
        .collect();
    assert_eq!(grounds.len(), 2);
    editor.edit(Edit::SelectMany {
        ids: grounds.iter().map(|ground| ground.id.number()).collect(),
        add: false,
    })?;
    editor.edit(Edit::Delete {})?;
    for ground in grounds {
        let placed = editor.edit(Edit::Place {
            kind: "GND".into(),
            at: ground.at.moved(1, 0),
        })?;
        let part = placed.parts.last().ok_or("Ground is missing")?;
        assert_eq!(part.kind, "GND");
        assert!(part.label.is_empty() && part.value.is_empty());
        assert_eq!(part.pins.len(), 1);
        assert_eq!(part.pins[0].offset, Point::new(0, 0));
        let moved = editor.edit(Edit::Move { dx: -1, dy: 0 })?;
        assert_eq!(
            moved.parts.last().ok_or("Moved Ground is missing")?.at,
            ground.at
        );
    }
    let voltage = |editor: &mut Editor| -> Result<f64, String> {
        let node = spice_netlist::node_at(editor.sheet.document(), Point::new(22, 12))
            .ok_or("Divider node is missing")?;
        let analysis = run(editor, AnalysisRequest::OperatingPoint)?;
        let column = analysis
            .table
            .columns
            .iter()
            .position(|name| name == &format!("V({node})"))
            .ok_or("Divider voltage is missing")?;
        Ok(analysis.table.rows[0][column])
    };
    let expected = 10.0 * 8.0 / (2.0 + 8.0);
    assert!((voltage(&mut editor)? - expected).abs() < 1e-10);
    let destination = super::super::editor_tests::test_file("native-placed-ground.tsc")
        .map_err(|why| why.to_string())?;
    editor.save(&destination)?;
    let mut reopened = Editor::default();
    reopened.open(&destination)?;
    let actual = voltage(&mut reopened)?;
    std::fs::remove_file(destination).map_err(|why| why.to_string())?;
    assert!((actual - expected).abs() < 1e-10);
    Ok(())
}

#[test]
fn newly_placed_native_stock_resistor_solves_before_save_and_after_reopen() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&native_example("analog/divider.tsc"))?;
    let placed = editor.edit(Edit::Place {
        kind: "R".into(),
        at: Point::new(22, 6),
    })?;
    let resistor = placed.parts.last().ok_or("Missing placed resistor")?;
    assert_eq!(resistor.value, "1k");
    for (from, to) in [
        (Point::new(22, 6), Point::new(22, 9)),
        (Point::new(27, 6), Point::new(33, 6)),
        (Point::new(33, 6), Point::new(33, 12)),
    ] {
        editor.edit(Edit::Wire { from, to })?;
    }
    let voltage = |editor: &mut Editor| -> Result<f64, String> {
        let prepared = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
        let pages = prepared.execute_pages()?;
        let run = editor
            .finish_analysis_pages(&prepared, pages)?
            .ok_or("Missing DC result")?;
        let node = spice_netlist::node_at(editor.sheet.document(), Point::new(22, 12))
            .ok_or("Missing divider node")?;
        let column = run
            .table
            .columns
            .iter()
            .position(|name| name == &format!("V({node})"))
            .ok_or("Missing divider voltage")?;
        Ok(run.table.rows[0][column])
    };
    let load = 8.0 * 1000.0 / (8.0 + 1000.0);
    let expected = 10.0 * load / (2.0 + load);
    assert!((voltage(&mut editor)? - expected).abs() < 1e-10);
    let destination = super::super::editor_tests::test_file("native-placed-divider.tsc")
        .map_err(|why| why.to_string())?;
    editor.save(&destination)?;
    let mut reopened = Editor::default();
    reopened.open(&destination)?;
    let after_reopen = voltage(&mut reopened)?;
    std::fs::remove_file(destination).map_err(|why| why.to_string())?;
    assert!((after_reopen - expected).abs() < 1e-10);
    Ok(())
}

#[test]
fn native_dc_operating_point_publishes_and_repeats_the_current_divider() -> Result<(), String> {
    let mut editor = Editor::default();
    let snapshot = editor.open(&native_example("analog/divider.tsc"))?;
    assert!(!editor.analysis_status().can_repeat);
    let source = snapshot
        .parts
        .iter()
        .find(|part| part.kind == "VS")
        .unwrap()
        .id
        .number();
    let node = spice_netlist::node_at(editor.sheet.document(), Point::new(22, 12)).unwrap();
    let column = format!("V({node})");
    let voltage = |result: &AnalysisRun| {
        let index = result
            .table
            .columns
            .iter()
            .position(|name| name == &column)
            .unwrap();
        result.table.rows[0][index]
    };

    let prepared = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let pages = prepared.execute_pages()?;
    let original = editor
        .finish_analysis_pages(&prepared, pages.clone())?
        .unwrap();
    assert_eq!(original.engine, "Built-in solver");
    assert_eq!(original.domain, "point");
    assert!((voltage(&original) - 8.0).abs() < 1e-10);
    assert!(matches!(
        editor.probe_nodal_voltage(&super::super::NodalProbeTarget {
            result_id: original.id.clone(),
            at: Point::new(22, 12),
            wire: None,
            part: None,
        })?,
        Some(super::super::NodalVoltageReading::Dc { voltage, .. })
            if (voltage - 8.0).abs() < 1e-10
    ));
    assert!(editor.analysis_status().can_repeat);
    assert!(editor.operating_point()?.contains("8.000000"));

    editor.edit(crate::Edit::Value {
        id: source,
        value: "5".into(),
    })?;
    let stale = editor.finish_analysis_pages(&prepared, pages).unwrap_err();
    assert!(stale.contains("circuit changed during analysis"));
    assert_eq!(editor.analysis_status().result.unwrap().id, original.id);
    let repeated = editor.prepare_analysis(AnalysisRequest::Repeat)?;
    let pages = repeated.execute_pages()?;
    let current = editor.finish_analysis_pages(&repeated, pages)?.unwrap();
    assert!((voltage(&current) - 4.0).abs() < 1e-10);
    assert_eq!(editor.analysis_status().pages.len(), 2);
    Ok(())
}

#[test]
fn native_dc_resolves_global_parameter_edits_after_save_and_reopen() -> Result<(), String> {
    use super::super::{editor_tests::test_file, global_parameters::GlobalParameterAction};

    let mut editor = Editor::default();
    let opened = editor.open(&native_example("analog/divider.tsc"))?;
    let top = opened
        .parts
        .iter()
        .find(|part| part.kind == "R" && part.value == "2")
        .ok_or("Missing 2 ohm series resistor")?
        .id;
    let supply = opened
        .parts
        .iter()
        .find(|part| part.kind == "VS")
        .ok_or("Missing divider supply")?
        .id;
    let set_base = |editor: &mut Editor, value: &str| -> Result<(), String> {
        let dialog = editor.open_global_parameters();
        let mut rows = dialog.rows;
        if let Some(row) = rows
            .iter_mut()
            .find(|row| row.name == "Base" || row.name.is_empty())
        {
            row.name = "Base".into();
            row.value = value.into();
        } else {
            rows.push(super::super::global_parameters::ParameterDraftRow {
                id: "voltage-divider-base".into(),
                name: "Base".into(),
                value: value.into(),
                visible: true,
            });
        }
        editor.change_global_parameters(&dialog.session, GlobalParameterAction::Accept { rows })?;
        Ok(())
    };
    let measure = |editor: &mut Editor| -> Result<f64, String> {
        let output = spice_netlist::node_at(editor.sheet.document(), Point::new(22, 12))
            .ok_or("Missing divider output")?;
        let result = run(editor, AnalysisRequest::OperatingPoint)?;
        let name = format!("V({output})");
        let column = result
            .table
            .columns
            .iter()
            .position(|column| column == &name)
            .ok_or("Missing divider voltage")?;
        Ok(result.table.rows[0][column])
    };

    set_base(&mut editor, "2")?;
    editor.edit(crate::Edit::Value {
        id: top.number(),
        value: "2 * Base".into(),
    })?;
    editor.edit(crate::Edit::Value {
        id: supply.number(),
        value: "8 + Base".into(),
    })?;
    let expected = |base: f64| (8.0 + base) * 8.0 / 2.0_f64.mul_add(base, 8.0);
    assert!((measure(&mut editor)? - expected(2.0)).abs() < 1e-10);
    let path = test_file("native-parameter-divider.tsc").map_err(|error| error.to_string())?;
    editor.save(&path)?;
    set_base(&mut editor, "6")?;
    editor.save(&path)?;
    let mut reopened = Editor::default();
    let opened = reopened.open(&path);
    std::fs::remove_file(path).map_err(|error| error.to_string())?;
    let reopened_snapshot = opened?;
    assert!(
        reopened_snapshot
            .parts
            .iter()
            .any(|part| part.value == "2 * Base")
    );
    assert!(
        reopened_snapshot
            .parts
            .iter()
            .any(|part| part.value == "8 + Base")
    );
    assert!((measure(&mut reopened)? - expected(6.0)).abs() < 1e-10);
    set_base(&mut reopened, "Base + 1")?;
    assert!(
        measure(&mut reopened)
            .unwrap_err()
            .contains("'Base' is defined in terms of itself")
    );
    assert!((measure(&mut editor)? - expected(6.0)).abs() < 1e-10);
    Ok(())
}

#[test]
fn native_dc_operating_point_uses_the_edited_generator_bias() -> Result<(), String> {
    let mut editor = Editor::default();
    let snapshot = editor.open(&native_example("analog/step.tsc"))?;
    let generator = snapshot
        .parts
        .iter()
        .find(|part| part.kind == "VG")
        .unwrap();
    assert_eq!(generator.value, "0");
    editor.edit(crate::Edit::Value {
        id: generator.id.number(),
        value: "2".into(),
    })?;
    let output = spice_netlist::node_at(editor.sheet.document(), Point::new(28, 20)).unwrap();
    let output = format!("V({output})");
    let run = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let column = run
        .table
        .columns
        .iter()
        .position(|name| name == &output)
        .unwrap();
    assert!((run.table.rows[0][column] - 2.0).abs() < 1e-8);
    assert_eq!(run.engine, "Built-in solver");
    Ok(())
}

#[test]
fn integration_default_applies_to_new_requests_and_repeat_freezes_the_result() -> Result<(), String>
{
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
    let gear = TransientIntegration {
        method: TransientIntegrationMethod::Gear,
        order: 4,
    };
    let trap = TransientIntegration {
        method: TransientIntegrationMethod::Trapezoidal,
        order: 2,
    };
    let mut workspace = crate::Workspace::default();
    workspace.configure_transient_integration(gear);
    workspace.new_document(true);
    let request = |integration| AnalysisRequest::Transient {
        settings: TransientSettings {
            integration,
            ..TransientSettings::default()
        },
    };
    let choice = |prepared: PreparedAnalysis| match prepared.plan {
        Plan::Transient { analysis, .. } => analysis.transient_integration(),
        _ => None,
    };
    assert_eq!(
        choice(workspace.active_mut().prepare_analysis(request(None))?),
        Some(gear)
    );
    workspace.configure_transient_integration(trap);
    let editor = workspace.active_mut();
    assert_eq!(
        choice(editor.prepare_analysis(AnalysisRequest::Repeat)?),
        Some(gear)
    );
    assert_eq!(editor.analysis_settings.transient.integration, None);
    assert_eq!(choice(editor.prepare_analysis(request(None))?), Some(trap));
    assert_eq!(
        choice(editor.prepare_analysis(request(Some(gear)))?),
        Some(gear)
    );
    // Keep a connected circuit while exercising the legacy 0x11 record.
    editor.open(&native_example("analog/step.tsc"))?;
    let mut legacy = schematic_file::transient_setup(editor.sheet.document())?.unwrap();
    legacy.integration = None;
    schematic_file::prepare_transient_setup(editor.sheet.document(), legacy)?
        .unwrap()
        .apply(&mut editor.sheet);
    let settings = editor.native_transient_settings()?;
    let prepared = editor.prepare_analysis(AnalysisRequest::Transient { settings })?;
    assert!(prepared.native_transient.as_ref().unwrap().edit.is_none());
    editor.accept_analysis_setup(&prepared);
    assert_eq!(choice(prepared), Some(trap));
    assert_eq!(editor.native_transient_settings()?.integration, None);
    editor.default_integration = Some(gear);
    let repeat = editor.prepare_analysis(AnalysisRequest::Repeat)?;
    assert!(repeat.native_transient.as_ref().unwrap().edit.is_none());
    assert_eq!(choice(repeat), Some(trap));
    editor.open(&native_example("analog/step.tsc"))?;
    let settings = editor.native_transient_settings()?;
    let saved = settings.integration;
    assert_ne!(saved, Some(gear));
    assert_eq!(
        choice(editor.prepare_analysis(AnalysisRequest::Transient { settings })?),
        saved
    );
    Ok(())
}

#[test]
fn native_transient_setup_is_scoped_to_the_current_open_circuit() -> Result<(), String> {
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};

    let mut editor = Editor::default();
    editor.open(&native_example("analog/step.tsc"))?;
    let status = editor.analysis_status();
    let Some(NativeSetupStatus::Ready { mut settings }) = status.native_transient else {
        return Err("The EULER circuit should supply its transient setup.".into());
    };
    assert!(status.settings.is_none());
    assert_eq!(settings.start_display, "0");
    // The native EULER stop is one representable step below 20 microseconds.
    // The editor must reopen it exactly, including when a short SI label rounds up.
    let saved = schematic_file::transient_setup(editor.sheet.document())?
        .unwrap()
        .stop;
    assert_eq!(saved.to_bits(), 20e-6_f64.to_bits() - 1);
    let shown = expression::evaluate(&settings.end_display).map_err(|e| e.to_string())?;
    assert_eq!(shown.to_bits(), saved.to_bits());
    assert_eq!(
        settings.starting_point,
        StartingPoint::CalculateOperatingPoint
    );
    assert!(settings.draw_excitation);
    assert_eq!(
        settings.integration,
        Some(TransientIntegration {
            method: TransientIntegrationMethod::Gear,
            order: 2
        })
    );
    let error = editor
        .prepare_analysis(AnalysisRequest::Transient {
            settings: TransientSettings {
                integration: Some(TransientIntegration {
                    method: TransientIntegrationMethod::Trapezoidal,
                    order: 4,
                }),
                ..settings.clone()
            },
        })
        .unwrap_err();
    assert!(
        error.contains("Trapezoidal integration order must be between 1 and 2"),
        "{error}"
    );
    settings.end_display = "0".into();
    let error = editor
        .prepare_analysis(AnalysisRequest::Transient { settings })
        .unwrap_err();
    assert!(error.contains("End display must be greater"), "{error}");
    assert!(!editor.analysis_status().can_repeat);
    assert!(!editor.sheet.document().is_modified());

    editor.open(&native_example("analog/legacy.tsc"))?;
    let Some(NativeSetupStatus::Ready { settings }) = editor.analysis_status().native_transient
    else {
        return Err("The TIMEDIAG circuit should supply its saved times.".into());
    };
    assert_eq!(settings.end_display, "2m");
    assert_eq!(settings.integration, None);
    editor.example();
    assert!(editor.analysis_status().native_transient.is_none());
    Ok(())
}

fn check_euler_step(result: &AnalysisRun, output: &str, bias: f64, initial_voltage: f64) {
    assert_eq!(result.title, "Transient Analysis");
    assert_eq!(result.domain, "time");
    assert_eq!(result.engine, "Built-in solver");
    let index = result
        .table
        .columns
        .iter()
        .position(|name| name == output)
        .unwrap();
    assert_eq!(result.table.columns[0], "time");
    let target = bias + 1.0;
    for row in &result.table.rows {
        // EULER.IPR calculates 1 - exp(-R*t/L). With a DC bias or stored
        // current the initial resistor voltage sets the exponential term.
        let attenuation = (-row[0] * (1e3 / 1e-3)).exp();
        let expected = (initial_voltage - target).mul_add(attenuation, target);
        assert!(
            (row[index] - expected).abs() < 5e-4,
            "{}: {} vs {expected}",
            row[0],
            row[index]
        );
    }
}

#[test]
fn native_triangle_wave_runs_all_three_ramps_with_dc_bias() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&native_example("analog/triangle.tsc"))?;
    let document = editor.sheet.document();
    // Isolate the original triangle source from the digital gate.
    let gate = document
        .parts()
        .iter()
        .find(|part| document.native_component_class(part.id) == Some(0x05ef))
        .ok_or("Missing digital gate")?
        .id;
    editor.edit(crate::Edit::Select {
        id: Some(gate.number()),
    })?;
    editor.edit(crate::Edit::Delete {})?;
    let settings = TransientSettings {
        start_display: "0".into(),
        end_display: "55m".into(),
        draw_excitation: true,
        starting_point: StartingPoint::ZeroInitialValues,
        ..editor.native_transient_settings()?
    };
    let result = run(&mut editor, AnalysisRequest::Transient { settings })?;
    assert_eq!(result.engine, "Built-in solver");
    let index = result
        .table
        .columns
        .iter()
        .position(|name| name == "Excitation V(V_IN)")
        .ok_or("Missing triangle excitation trace")?;
    for row in &result.table.rows {
        let cycle = (row[0] * 50.0).fract();
        let expected = if cycle <= 0.25 {
            8.0_f64.mul_add(cycle, 2.0)
        } else if cycle <= 0.75 {
            (-8.0_f64).mul_add(cycle, 6.0)
        } else {
            8.0_f64.mul_add(cycle, -6.0)
        };
        assert!((row[index] - expected).abs() < 1e-12, "time {}", row[0]);
    }
    let repeat = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(repeat.table.rows, result.table.rows);
    Ok(())
}

#[test]
fn native_cosine_wave_runs_the_rc_filter_at_its_saved_frequency() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&native_example("analog/rc.tsc"))?;
    let settings = TransientSettings {
        start_display: "0".into(),
        end_display: "45m".into(),
        draw_excitation: true,
        starting_point: StartingPoint::ZeroInitialValues,
        ..editor.native_transient_settings()?
    };
    let result = run(&mut editor, AnalysisRequest::Transient { settings })?;
    assert_eq!(result.engine, "Built-in solver");
    let index = result
        .table
        .columns
        .iter()
        .position(|name| name == "Excitation V(VG1)")
        .ok_or("Missing cosine excitation trace")?;
    for row in &result.table.rows {
        let expected = (std::f64::consts::TAU * 50.0 * row[0]).cos();
        assert!((row[index] - expected).abs() < 1e-12, "time {}", row[0]);
    }
    let repeat = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(repeat.table.rows, result.table.rows);
    Ok(())
}

#[test]
fn native_initial_condition_1_forces_startup_voltage_and_releases_the_node() -> Result<(), String> {
    use StartingPoint::{CalculateOperatingPoint, UseInitialConditions, ZeroInitialValues};
    let mut editor = Editor {
        symbols: crate::editor::measurement_symbols::symbols(),
        ..Editor::default()
    };
    editor.open(&native_example("measurements/initial.tsc"))?;
    let document = editor.sheet.document();
    let marker = document
        .parts()
        .iter()
        .find(|part| part.kind == "InitialCondition1")
        .ok_or("Missing loaded startup marker")?;
    assert_eq!(document.native_component_class(marker.id), Some(0x0252));
    assert_eq!(marker.joins(), [Point::new(21, 8)]);
    for (starting_point, initial) in [
        (CalculateOperatingPoint, 1.25_f64),
        (UseInitialConditions, 1.25),
        (ZeroInitialValues, 0.0),
    ] {
        let request = AnalysisRequest::Transient {
            settings: TransientSettings {
                end_display: "500u".into(),
                starting_point,
                draw_excitation: false,
                ..TransientSettings::default()
            },
        };
        let result = run(&mut editor, request.clone())?;
        assert_eq!(result.engine, "Built-in solver");
        let check = |result: &AnalysisRun, tolerance| -> Result<(), String> {
            let (output, _) = energy_storage_columns(result)?;
            assert!((result.table.rows[0][output] - initial).abs() < 1e-9);
            for row in &result.table.rows {
                let expected = (initial - 9.0).mul_add((-row[0] / 1e-3).exp(), 9.0);
                assert!(
                    (row[output] - expected).abs() < tolerance,
                    "{starting_point:?}: {row:?}"
                );
            }
            Ok(())
        };
        check(&result, 0.003)?;
        if std::env::var_os("TIARA_SPICE").is_some() {
            let mut prepared = editor.prepare_analysis(request)?;
            prepared
                .netlist
                .lines
                .push("Bprobe probestart 0 V=0".into());
            let result = prepared.execute()?;
            assert_eq!(result.engine, "External simulator");
            let result = editor.finish_analysis(&prepared, result)?;
            check(&result, 0.02)?;
            if starting_point == UseInitialConditions {
                let previous = serde_json::to_value(editor.analysis_status().result).unwrap();
                prepared
                    .netlist
                    .lines
                    .push(".TIARA_INITIAL ConflictingPreset 2 0 3.5".into());
                let refusal = prepared.execute().unwrap_err();
                assert!(refusal.contains("ConflictingPreset"), "{refusal}");
                assert_eq!(
                    serde_json::to_value(editor.analysis_status().result).unwrap(),
                    previous
                );
            }
        }
    }
    Ok(())
}

#[test]
fn native_nodeset1_guides_bias_without_forcing_the_dc_or_transient_output() -> Result<(), String> {
    use StartingPoint::{CalculateOperatingPoint, UseInitialConditions, ZeroInitialValues};
    let mut editor = Editor {
        symbols: crate::editor::measurement_symbols::symbols(),
        ..Editor::default()
    };
    editor.open(&native_example("measurements/hint.tsc"))?;
    let document = editor.sheet.document();
    let hint = document
        .parts()
        .iter()
        .find(|part| part.kind == "Nodeset1")
        .ok_or("Missing loaded Nodeset1")?;
    assert_eq!(document.native_component_class(hint.id), Some(0x0254));
    assert_eq!(hint.joins(), [Point::new(21, 8)]);
    let hint_card = ".TIARA_NODESET NS1 2 0 1.25e0";
    let mut point = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    assert!(
        point.netlist.lines.iter().any(|line| line == hint_card),
        "{:?}",
        point.netlist.lines
    );
    let released = point.execute()?;
    let (output, _) = energy_storage_columns(&released)?;
    assert!((released.table.rows[0][output] - 9.0).abs() < 1e-8);
    if std::env::var_os("TIARA_SPICE").is_some() {
        point.netlist.lines.push("Bprobe probenodeset 0 V=0".into());
        let external = point.execute()?;
        assert_eq!(external.engine, "External simulator");
        let (output, _) = energy_storage_columns(&external)?;
        assert!((external.table.rows[0][output] - 9.0).abs() < 1e-8);
    }
    for (starting_point, initial) in [
        (CalculateOperatingPoint, 9.0),
        (UseInitialConditions, 0.0),
        (ZeroInitialValues, 0.0),
    ] {
        let transient = editor.prepare_analysis(AnalysisRequest::Transient {
            settings: TransientSettings {
                end_display: "500u".into(),
                starting_point,
                draw_excitation: false,
                ..TransientSettings::default()
            },
        })?;
        assert_eq!(
            transient.netlist.lines.iter().any(|line| line == hint_card),
            starting_point == CalculateOperatingPoint
        );
        let result = transient.execute()?;
        let (output, _) = energy_storage_columns(&result)?;
        assert!((result.table.rows[0][output] - initial).abs() < 1e-8);
    }
    Ok(())
}

#[test]
fn contradictory_nodesets_keep_the_previous_page_and_never_request_a_second_solver()
-> Result<(), String> {
    let mut editor = Editor {
        symbols: crate::editor::measurement_symbols::symbols(),
        ..Editor::default()
    };
    editor.open(&native_example("measurements/hint.tsc"))?;
    let previous = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    for request in [
        AnalysisRequest::OperatingPoint,
        AnalysisRequest::Transient {
            settings: TransientSettings {
                end_display: "500u".into(),
                starting_point: StartingPoint::CalculateOperatingPoint,
                ..TransientSettings::default()
            },
        },
    ] {
        let mut prepared = editor.prepare_analysis(request)?;
        assert!(
            prepared
                .netlist
                .lines
                .iter()
                .any(|line| line == ".TIARA_NODESET NS1 2 0 1.25e0")
        );
        // Reverse the terminal order of the second hint. Its signed voltage
        // conflicts with the original 1.25 V at the capacitor's positive pin.
        prepared
            .netlist
            .lines
            .push(".TIARA_NODESET NS_CONFLICT 0 2 -2".into());
        let error = prepared
            .execute_with_fallback(|_, _| panic!("contradictory hints must stop before fallback"))
            .unwrap_err();
        assert!(
            error.contains("NS_CONFLICT") && error.contains("conflicts"),
            "{error}"
        );
        let retained = editor.analysis_status().result.unwrap();
        assert_eq!(retained.id, previous.id);
        assert_eq!(retained.table.rows, previous.table.rows);
    }
    Ok(())
}

#[test]
fn placed_native_nodeset_reopens_with_edited_voltage_and_guides_the_working_point()
-> Result<(), String> {
    use std::io::Cursor;
    use tiara_circuit::obss::Container;

    if std::env::var_os("TIARA_TINA_HOME").is_none() {
        return Ok(());
    }
    let path = super::super::editor_tests::test_file("native-placed-nodeset.tsc")
        .map_err(|why| why.to_string())?;
    let exercise = || {
        let library = crate::ComponentLibrary::from_environment();
        let listed = library
            .snapshot()
            .groups
            .into_iter()
            .flat_map(|group| group.entries)
            .find(|entry| entry.id == "id_component_nodeset1")
            .ok_or("Missing Special palette entry")?;
        assert_eq!(listed.native_kind, Some("Nodeset1"));
        let entry = library.component(&listed.key)?;
        let mut editor = Editor::default();
        let opened = editor.open(&native_example("analog/divider.tsc"))?;
        let preview = editor.preview_component(&entry)?;
        assert_eq!(preview.part.kind, "Nodeset1");
        assert!(preview.symbol.available);
        assert_eq!(preview.part.pins[0].name, "+");
        let finder = editor.open_finder(&library)?;
        editor.change_finder_input(
            &finder.session,
            "Nodeset1".into(),
            Some(tiara_core::component_finder::MatchPosition::Anywhere),
        )?;
        let found = editor.search_finder(&finder.session, &library)?;
        let choice = editor.insert_finder(&found.session, &found.revision, &library)?;
        assert_eq!(choice.tool, format!("component:{}", listed.key));

        let point = Point::new(22, 12);
        let placed = editor.place_component(&entry, point)?;
        let marker = placed.parts.last().ok_or("Missing placed Nodeset1")?;
        assert_eq!((marker.label.as_str(), marker.value.as_str()), ("NS1", "0"));
        assert_eq!(marker.joins(), [point]);
        assert_eq!(&placed.parts[..opened.parts.len()], opened.parts.as_slice());
        assert_eq!(editor.edit(Edit::Undo {})?.parts, opened.parts);
        assert_eq!(editor.edit(Edit::Redo {})?.parts, placed.parts);
        editor.edit(Edit::Select {
            id: Some(marker.id.number()),
        })?;
        let properties = editor.component_properties(marker.id.number())?;
        assert!(
            editor
                .apply_component_properties(&properties.session, "NS1".into(), "unknown".into())
                .is_err()
        );
        assert_eq!(editor.snapshot().parts, placed.parts);
        editor.apply_component_properties(&properties.session, "NS1".into(), "700m".into())?;
        editor.save(&path)?;

        let (_, payload) = native_test_payload(&path)?;
        let record = Container::open(Cursor::new(&payload))
            .and_then(|mut file| file.find(0x0254))
            .map_err(|why| why.to_string())?
            .ok_or("Missing saved Nodeset1 class")?;
        assert_eq!(record.sub, 0x47);
        let offset = usize::try_from(record.data_at).map_err(|why| why.to_string())?;
        let label_size = u32::from_le_bytes(payload[offset + 9..offset + 13].try_into().unwrap());
        let body = offset + 13 + label_size as usize * 2;
        assert_eq!(&payload[body..body + 6], &[0, 0, 1, 0, 0, 0]);
        let mut reopened = Editor::default();
        let persisted = reopened.open(&path)?;
        let marker = persisted.parts.last().ok_or("Missing reopened Nodeset1")?;
        assert_eq!(
            (marker.label.as_str(), marker.value.as_str()),
            ("NS1", "700m")
        );
        assert_eq!(marker.pins, preview.part.pins);
        assert_eq!(marker.joins(), [point]);
        let repeat = reopened.last_component(&reopened.interactive_owner(), &library)?;
        assert_eq!(repeat.tool, format!("component:{}", listed.key));
        let node = spice_netlist::node_at(reopened.sheet.document(), point)
            .ok_or("Missing biased node")?;
        let prepared = reopened.prepare_analysis(AnalysisRequest::OperatingPoint)?;
        let hint = prepared
            .netlist
            .lines
            .iter()
            .find_map(|line| line.strip_prefix(&format!(".TIARA_NODESET NS1 {node} 0 ")))
            .ok_or("Missing edited convergence hint in the reopened deck")?;
        assert!((hint.parse::<f64>().map_err(|why| why.to_string())? - 0.7).abs() < 1e-12);
        let result = prepared.execute()?;
        let output = result
            .table
            .columns
            .iter()
            .position(|name| name == &format!("V({node})"))
            .ok_or("Missing released working point")?;
        let expected = 10.0 * 8.0 / (2.0 + 8.0);
        assert!((result.table.rows[0][output] - expected).abs() < 1e-9);
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(path);
    result
}

#[test]
fn native_charged_capacitor_and_energy_storing_inductor_start_in_all_modes() -> Result<(), String> {
    use StartingPoint::{CalculateOperatingPoint, UseInitialConditions, ZeroInitialValues};

    for (fixture, tag, label, time_constant, saved_voltage, operating_voltage, zero_voltage) in [
        (
            "measurements/charged.tsc",
            0x0226,
            "C1",
            1e-3,
            6.0_f64,
            15.0,
            0.0,
        ),
        (
            "measurements/magnetized.tsc",
            0x0227,
            "L2",
            0.52e-3,
            -85.0,
            0.0,
            15.0,
        ),
    ] {
        let mut editor = Editor {
            symbols: crate::editor::measurement_symbols::symbols(),
            ..Editor::default()
        };
        editor.open(&native_example(fixture))?;
        let document = editor.sheet.document();
        let part = document
            .parts()
            .iter()
            .find(|part| part.label == label)
            .ok_or("Missing native energy storage component")?;
        assert_eq!(document.native_component_class(part.id), Some(tag));
        assert_eq!(part.joins(), [Point::new(31, 20), Point::new(31, 25)]);
        let transient = |starting_point| AnalysisRequest::Transient {
            settings: TransientSettings {
                end_display: "500u".into(),
                starting_point,
                draw_excitation: false,
                ..TransientSettings::default()
            },
        };
        for (starting_point, initial) in [
            (UseInitialConditions, saved_voltage),
            (CalculateOperatingPoint, operating_voltage),
            (ZeroInitialValues, zero_voltage),
        ] {
            let result = run(&mut editor, transient(starting_point))?;
            assert_eq!(result.engine, "Built-in solver");
            let (voltage, current) = energy_storage_columns(&result)?;
            let steady_voltage = if tag == 0x0226 { 15.0 } else { 0.0 };
            for (index, row) in result.table.rows.iter().enumerate() {
                // The native fixture has a 15 V source and 1 kΩ resistor.
                let expected = (initial - steady_voltage)
                    .mul_add((-row[0] / time_constant).exp(), steady_voltage);
                let expected_source_current = (expected - 15.0) / 1000.0;
                let tolerance = if index == 0 { 1e-8 } else { 0.1 };
                assert!(
                    (row[voltage] - expected).abs() < tolerance,
                    "{label} {starting_point:?}: {row:?}"
                );
                assert!((row[current] - expected_source_current).abs() < tolerance / 1000.0);
            }
        }
        if std::env::var_os("TIARA_SPICE").is_some() {
            let mut prepared = editor.prepare_analysis(transient(UseInitialConditions))?;
            prepared
                .netlist
                .lines
                .push("Bprobe probesaved 0 V=0".into());
            let result = prepared.execute()?;
            assert_eq!(result.engine, "External simulator");
            let (voltage, _) = energy_storage_columns(&result)?;
            let current = result
                .table
                .columns
                .iter()
                .position(|name| name == &format!("I({label})"))
                .ok_or("Missing external storage current")?;
            let first = &result.table.rows[0];
            assert!((first[voltage] - saved_voltage).abs() < 1e-8);
            assert!((first[current] - (15.0 - saved_voltage) / 1000.0).abs() < 1e-10);
        }
    }
    Ok(())
}

fn energy_storage_columns(run: &AnalysisRun) -> Result<(usize, usize), String> {
    let columns = &run.table.columns;
    let voltage = columns
        .iter()
        .position(|name| name == "V(2)")
        .ok_or("Missing native RC or RL output")?;
    let current = columns
        .iter()
        .position(|name| name == "I(V1)" || name == "I(VS1)")
        .ok_or("Missing native source current")?;
    Ok((voltage, current))
}

#[test]
fn placed_native_energy_storage_reopens_and_simulates_edited_presets() -> Result<(), String> {
    use tiara_circuit::schematic_file::StorageStartup;

    if std::env::var_os("TIARA_TINA_HOME").is_none() {
        return Ok(());
    }
    let path = super::super::editor_tests::test_file("placed-energy-storage.tsc")
        .map_err(|why| why.to_string())?;
    let library = crate::ComponentLibrary::from_environment();
    let catalogue = library.snapshot();
    let exercise = || {
        for (registry_id, kind, tag, default, nominal, startup, initial, steady) in [
            (
                "id_component_charged_capacitor",
                "ChargedCapacitor",
                0x0226,
                "100n",
                "1u",
                "6",
                [6.0_f64, 15.0, 0.0],
                15.0_f64,
            ),
            (
                "id_component_energy_storing_inductor",
                "EnergyStoringInductor",
                0x0227,
                "1m",
                "1",
                "5m",
                [10.0, 0.0, 15.0],
                0.0,
            ),
        ] {
            let fixture = std::fs::read(native_example("measurements/socket.tsc"))
                .map_err(|why| why.to_string())?;
            std::fs::write(&path, &fixture).map_err(|why| why.to_string())?;
            let mut editor = Editor::default();
            editor.open(&path)?;
            let component = catalogue
                .groups
                .iter()
                .flat_map(|group| &group.entries)
                .find(|entry| entry.id == registry_id)
                .ok_or("Missing installed registry entry")?;
            assert_eq!(component.native_kind, Some(kind));
            let entry = library.component(&component.key)?;
            let preview = editor.preview_component(&entry)?;
            assert!(preview.symbol.available);
            assert_eq!(preview.part.pins.len(), 2);
            let placed = editor
                .place_component(&entry, Point::new(31, 20))
                .map_err(|why| format!("Place {kind}: {why}"))?;
            let part = placed
                .parts
                .iter()
                .find(|part| part.kind == kind)
                .ok_or("Missing newly placed component")?;
            let id = part.id.number();
            assert_eq!(part.value, default);
            editor.edit(Edit::Select { id: Some(id) })?;
            editor.edit(Edit::Rotate {})?;
            let startup = StorageStartup {
                enabled: true,
                value: startup.into(),
            };
            edit_placed_storage_preset(&mut editor, id, nominal, &startup)?;
            assert_eq!(
                std::fs::read(&path).map_err(|why| why.to_string())?,
                fixture
            );
            editor
                .save(&path)
                .map_err(|why| format!("Save {kind}: {why}"))?;
            editor.open(&path)?;
            let document = editor.sheet.document();
            let part = document
                .parts()
                .iter()
                .find(|part| part.kind == kind)
                .ok_or("Missing reopened component")?;
            assert_eq!(document.native_component_class(part.id), Some(tag));
            assert_eq!(part.joins(), [Point::new(31, 20), Point::new(31, 25)]);
            assert_eq!(part.value, nominal);
            let id = part.id.number();
            editor.edit(Edit::Select { id: Some(id) })?;
            assert_eq!(
                editor.component_properties(id)?.storage_startup,
                Some(startup)
            );
            verify_placed_storage_transient(&mut editor, kind, initial, steady)?;
        }
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(path);
    result
}

#[test]
fn legacy_native_storage_reopens_and_simulates_edited_presets() -> Result<(), String> {
    use std::io::Cursor;
    use tiara_circuit::{obss::Container, schematic_file::StorageStartup};

    let path = super::super::editor_tests::test_file("native-legacy-storage.tsc")
        .map_err(|why| why.to_string())?;
    let exercise = || {
        for (fixture, kind, tag, nominal, value, initial, steady) in [
            (
                "measurements/legacy-c.tsc",
                "C",
                0x020b,
                "0.000001",
                "6",
                [6.0, 15.0, 0.0],
                15.0,
            ),
            (
                "measurements/legacy-l.tsc",
                "L",
                0x020c,
                "1",
                "0.005",
                [10.0, 0.0, 15.0],
                0.0,
            ),
        ] {
            std::fs::copy(native_example(fixture), &path).map_err(|why| why.to_string())?;
            let mut editor = Editor::default();
            editor.open(&path)?;
            let id = native_component_id(&editor, tag)?;
            editor.edit(Edit::Select { id: Some(id) })?;
            assert_eq!(
                editor.component_properties(id)?.storage_startup_can_disable,
                Some(false)
            );
            let startup = StorageStartup {
                enabled: true,
                value: value.into(),
            };
            edit_placed_storage_preset(&mut editor, id, nominal, &startup)?;
            editor.save(&path)?;

            let (_, saved) = native_test_payload(&path)?;
            let record = Container::open(Cursor::new(&saved))
                .and_then(|mut container| container.find(tag))
                .map_err(|why| why.to_string())?
                .ok_or("Missing saved legacy storage record")?;
            assert_eq!(record.sub, 0x39);
            editor.open(&path)?;
            let id = native_component_id(&editor, tag)?;
            editor.edit(Edit::Select { id: Some(id) })?;
            let properties = editor.component_properties(id)?;
            assert_eq!(properties.part.value, nominal);
            assert_eq!(properties.storage_startup, Some(startup));
            assert_eq!(properties.storage_startup_can_disable, Some(false));
            verify_placed_storage_transient(&mut editor, kind, initial, steady)?;
        }
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(path);
    result
}

fn native_component_id(editor: &Editor, tag: u16) -> Result<u32, String> {
    let document = editor.sheet.document();
    document
        .parts()
        .iter()
        .find(|part| document.native_component_class(part.id) == Some(tag))
        .map(|part| part.id.number())
        .ok_or_else(|| format!("Missing native component 0x{tag:04x}"))
}

fn edit_placed_storage_preset(
    editor: &mut Editor,
    id: u32,
    nominal: &str,
    startup: &tiara_circuit::schematic_file::StorageStartup,
) -> Result<(), String> {
    let before = editor.snapshot();
    let properties = editor.component_properties(id)?;
    let baseline = properties
        .storage_startup
        .ok_or("Missing default storage preset")?;
    assert!(baseline.enabled);
    assert_eq!(baseline.value, "0");
    editor.cancel_component_properties(&properties.session);
    assert_eq!(editor.snapshot().parts, before.parts);
    let properties = editor.component_properties(id)?;
    editor.apply_component_properties_with_parameters(
        &properties.session,
        properties.part.label,
        nominal.into(),
        None,
        Some(startup),
    )?;
    Ok(())
}

fn verify_placed_storage_transient(
    editor: &mut Editor,
    kind: &str,
    initial_voltages: [f64; 3],
    steady: f64,
) -> Result<(), String> {
    use StartingPoint::{CalculateOperatingPoint, UseInitialConditions, ZeroInitialValues};

    for (starting_point, initial) in [
        UseInitialConditions,
        CalculateOperatingPoint,
        ZeroInitialValues,
    ]
    .into_iter()
    .zip(initial_voltages)
    {
        let result = run(
            editor,
            AnalysisRequest::Transient {
                settings: TransientSettings {
                    end_display: "500u".into(),
                    starting_point,
                    draw_excitation: false,
                    ..TransientSettings::default()
                },
            },
        )?;
        assert_eq!(result.engine, "Built-in solver");
        let (voltage, current) = energy_storage_columns(&result)?;
        assert!(result.table.rows.len() > 1);
        for (index, row) in result.table.rows.iter().enumerate() {
            let expected = (initial - steady).mul_add((-row[0] / 1e-3).exp(), steady);
            let tolerance = if index == 0 { 1e-8 } else { 0.1 };
            assert!(
                (row[voltage] - expected).abs() < tolerance,
                "{kind} {starting_point:?}: {row:?}"
            );
            assert!((row[current] - (expected - 15.0) / 1000.0).abs() < tolerance / 1000.0);
        }
    }
    Ok(())
}

#[test]
fn native_saved_capacitor_voltage_reaches_transient_repeat_and_both_fourier_workflows()
-> Result<(), String> {
    let voltage = -0.75_f64;
    let mut editor = Editor::default();
    editor.open(&native_example("measurements/decay.tsc"))?;
    let document = editor.sheet.document();
    let capacitor = document
        .parts()
        .iter()
        .find(|part| part.kind == "C")
        .ok_or("Missing C")?;
    let nodes = capacitor
        .joins()
        .into_iter()
        .map(|point| spice_netlist::node_at(document, point))
        .collect::<Option<Vec<_>>>()
        .ok_or("Missing RC terminal")?;
    let (output, expected) = match nodes.as_slice() {
        [first, second] if second == "0" => (format!("V({first})"), voltage),
        [first, second] if first == "0" => (format!("V({second})"), -voltage),
        _ => return Err("The fixture capacitor must connect to ground".into()),
    };
    let transient = |starting_point| AnalysisRequest::Transient {
        settings: TransientSettings {
            end_display: "1m".into(),
            starting_point,
            draw_excitation: false,
            ..TransientSettings::default()
        },
    };
    let zero = run(&mut editor, transient(StartingPoint::ZeroInitialValues))?;
    let saved = run(&mut editor, transient(StartingPoint::UseInitialConditions))?;
    assert_eq!(saved.engine, "Built-in solver");
    let column = saved
        .table
        .columns
        .iter()
        .position(|name| name == &output)
        .ok_or("Missing sampled output")?;
    assert!((saved.table.rows[0][column] - expected).abs() < 1e-10);
    for (charged, empty) in saved.table.rows.iter().zip(&zero.table.rows) {
        let difference = expected * (-charged[0] / 1e-3).exp();
        assert!((charged[column] - empty[column] - difference).abs() < 2e-4);
    }
    assert_eq!(
        run(&mut editor, AnalysisRequest::Repeat)?.table.rows,
        saved.table.rows
    );

    if std::env::var_os("TIARA_SPICE").is_some() {
        let mut prepared =
            editor.prepare_analysis(transient(StartingPoint::UseInitialConditions))?;
        prepared
            .netlist
            .lines
            .push("Bprobe probesaved 0 V=0".into());
        let external = prepared.execute()?;
        assert_eq!(external.engine, "External simulator");
        let column = external
            .table
            .columns
            .iter()
            .position(|name| name == &output)
            .ok_or("Missing the external RC output")?;
        let actual = external.table.rows[0][column];
        assert!((actual - expected).abs() < 1e-9, "{actual}");
        assert_eq!(
            editor.finish_analysis(&prepared, external)?.engine,
            "External simulator"
        );
    }

    let mean = expected * (1.0 - (-1.0_f64).exp());
    check_saved_rc_fourier(&mut editor, &output, mean)
}

fn check_saved_rc_fourier(editor: &mut Editor, output: &str, mean: f64) -> Result<(), String> {
    use super::super::fourier::SeriesSettings;

    let mut series_dc = |starting_point| {
        let dialog = editor.open_series(None)?;
        let calculation = editor
            .prepare_series(
                &dialog.id,
                SeriesSettings {
                    start_time: "0".into(),
                    base_frequency: "1k".into(),
                    samples: "128".into(),
                    harmonics: "8".into(),
                    format: tiara_core::fourier::CoefficientFormat::SineCosine,
                    output: output.to_owned(),
                    starting_point,
                },
            )?
            .execute()?;
        editor.accept_series(calculation, |_| Ok(()))?.rows[0].values[0]
            .ok_or_else(|| "Missing series DC term".to_owned())
    };
    assert!(
        (series_dc(StartingPoint::UseInitialConditions)?
            - series_dc(StartingPoint::ZeroInitialValues)?
            - mean)
            .abs()
            < 0.005
    );

    let mut spectrum_dc = |starting_point| {
        let mut dialog =
            serde_json::to_value(editor.open_spectrum(None)?).map_err(|why| why.to_string())?;
        let id = dialog["id"]
            .as_str()
            .ok_or("Missing spectrum session")?
            .to_owned();
        let draft = &mut dialog["settings"];
        draft["endTime"] = "1m".into();
        draft["maximumFrequency"] = "4k".into();
        draft["samples"] = "128".into();
        draft["mode"] = "spectrum".into();
        draft["output"] = output.into();
        draft["startingPoint"] =
            serde_json::to_value(starting_point).map_err(|why| why.to_string())?;
        let settings = serde_json::from_value(draft.take()).map_err(|why| why.to_string())?;
        let completed = editor
            .prepare_spectrum(
                &id,
                settings,
                crate::analysis_options::DEFAULT_NUMERIC_PRECISION,
            )?
            .execute()?;
        let spectrum = editor
            .finish_spectrum(completed, 0)?
            .result
            .ok_or("Missing spectrum result")?;
        assert!(spectrum.table.rows[0][0].abs() < 1e-12);
        Ok::<_, String>(spectrum.table.rows[0][1])
    };
    assert!(
        (spectrum_dc(StartingPoint::UseInitialConditions)?
            - spectrum_dc(StartingPoint::ZeroInitialValues)?
            - mean)
            .abs()
            < 0.005
    );
    Ok(())
}

#[test]
fn native_square_wave_runs_a_square_pulse_and_repeats() -> Result<(), String> {
    let mut editor = Editor::default();
    let snapshot = editor.open(&native_example("analog/square.tsc"))?;
    let id = snapshot
        .parts
        .iter()
        .find(|part| part.kind == "VG")
        .ok_or("Missing square-wave generator")?
        .id;
    let settings = TransientSettings {
        start_display: "0".into(),
        end_display: "3m".into(),
        draw_excitation: true,
        starting_point: StartingPoint::ZeroInitialValues,
        ..editor.native_transient_settings()?
    };
    let result = run(&mut editor, AnalysisRequest::Transient { settings })?;
    assert_eq!(result.engine, "Built-in solver");
    let caption = format!("Excitation V(V_{})", id.number());
    let column = result
        .table
        .columns
        .iter()
        .position(|name| name == &caption)
        .ok_or("Missing square-wave excitation trace")?;
    assert!((result.table.rows[0][column] - 1.0).abs() < 1e-12);
    for (time, level) in [
        (0.25e-3_f64, 1.0),
        (0.75e-3, -1.0),
        (1.25e-3, 1.0),
        (2.75e-3, -1.0),
    ] {
        let sample = result
            .table
            .rows
            .iter()
            .min_by(|a, b| (a[0] - time).abs().total_cmp(&(b[0] - time).abs()))
            .ok_or("Missing transient sample")?;
        assert!((sample[0] - time).abs() < 10e-6, "time {}", sample[0]);
        assert!((sample[column] - level).abs() < 1e-12, "time {}", sample[0]);
    }
    let repeated = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(repeated.table.rows, result.table.rows);
    assert_eq!(repeated.table.columns, result.table.columns);
    Ok(())
}

#[test]
fn native_sinusoid_runs_through_tauri_with_the_saved_phase() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&native_example("analog/filter.tsc"))?;
    let result = generator_transient(&mut editor, "10m")?;
    assert_eq!(result.engine, "Built-in solver");
    let column = generator_excitation_column(&result)?;
    for row in &result.table.rows {
        // The saved one-volt tone is sin(2*pi*200*t - 90 degrees).
        let expected = -(std::f64::consts::TAU * 200.0 * row[0]).cos();
        assert!((row[column] - expected).abs() < 1e-12, "time {}", row[0]);
    }
    let repeated = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(repeated.table.rows, result.table.rows);
    assert_eq!(repeated.table.columns, result.table.columns);
    Ok(())
}

#[test]
fn native_generator_preview_samples_all_seven_modes_without_applying_properties()
-> Result<(), String> {
    use crate::Edit;
    use tiara_circuit::global_parameters::{GlobalParameterRow, GlobalParameters};
    use tiara_circuit::schematic_file::{GeneratorSignal, GeneratorSignalKind::*};

    let mut editor = Editor::default();
    let snapshot = editor.open(&native_example("analog/filter.tsc"))?;
    let id = snapshot
        .parts
        .iter()
        .find(|part| part.label == "Vin")
        .ok_or("Missing Vin")?
        .id;
    editor.sheet.set_global_parameters(GlobalParameters {
        rows: vec![
            GlobalParameterRow::new("Gain", "1", true),
            GlobalParameterRow::new("Bias", "1", true),
        ],
        objects: Vec::new(),
    });
    let before = editor.edit(Edit::Select {
        id: Some(id.number()),
    })?;
    let session = editor.component_properties(id.number())?.session;
    let amplitude = "2 * Gain";
    let cases: [(_, &[&str], f64, &[f64]); 7] = [
        (Pulse, &[amplitude, "1m"], 0.001, &[3.0, 1.0]),
        (UnitStep, &[amplitude, "1m"], 0.001, &[1.0, 3.0]),
        (
            Trapezoidal,
            &[amplitude, "-2", "1m", "2m", "1m", "1m", "2m", "1m", "1m"],
            0.002,
            &[3.0],
        ),
        (Sine, &[amplitude, "50", "0"], 0.005, &[3.0]),
        (Square, &[amplitude, "50", "0"], 0.01, &[3.0, -1.0]),
        (Triangle, &[amplitude, "50"], 0.005, &[3.0]),
        (Cosine, &[amplitude, "50", "0"], 0.0, &[3.0]),
    ];
    for (kind, fields, time, expected) in cases {
        let signal = GeneratorSignal {
            kind,
            values: fields.iter().map(|field| (*field).into()).collect(),
        };
        let preview = editor.preview_component_signal(&session, "Bias", &signal)?;
        assert_eq!(preview.unit, "V");
        let levels: Vec<_> = preview
            .points
            .iter()
            .filter(|point| (point[0] - time).abs() < 1e-14)
            .map(|point| point[1])
            .collect();
        assert_eq!(levels.len(), expected.len(), "{kind:?}: {levels:?}");
        for (&level, &wanted) in levels.iter().zip(expected) {
            assert!((level - wanted).abs() < 1e-12, "{kind:?}: {level}");
        }
    }
    assert_eq!(editor.snapshot().parts, before.parts);
    assert_eq!(editor.snapshot().can_undo, before.can_undo);
    let invalid = GeneratorSignal {
        kind: Square,
        values: vec!["1".into(), "50".into(), "10m".into()],
    };
    assert!(
        editor
            .preview_component_signal(&session, "Bias", &invalid)
            .unwrap_err()
            .contains("rise/fall time")
    );
    editor.cancel_component_properties(&session);
    assert!(
        editor
            .preview_component_signal(&session, "Bias", &invalid)
            .unwrap_err()
            .contains("no longer active")
    );
    Ok(())
}

#[test]
fn native_current_generator_preview_uses_amperes_on_a_legacy_card() -> Result<(), String> {
    use crate::Edit;
    use tiara_circuit::schematic_file::{GeneratorSignal, GeneratorSignalKind};

    let mut editor = meter_editor();
    let snapshot = editor.open(&native_example("meters/divider.tsc"))?;
    let id = snapshot
        .parts
        .iter()
        .find(|part| part.label == "Ig, ")
        .ok_or("Missing Ig")?
        .id;
    editor.edit(Edit::Select {
        id: Some(id.number()),
    })?;
    let session = editor.component_properties(id.number())?.session;
    let signal = GeneratorSignal {
        kind: GeneratorSignalKind::Pulse,
        values: vec!["2m".into(), "1m".into()],
    };
    let preview = editor.preview_component_signal(&session, "10m", &signal)?;
    assert_eq!(preview.unit, "A");
    let levels: Vec<_> = preview
        .points
        .iter()
        .filter(|point| point[0].abs() < 1e-14)
        .map(|point| point[1])
        .collect();
    assert_eq!(levels, [0.010, 0.012]);
    Ok(())
}

#[test]
fn native_generator_properties_accept_atomically_and_run_the_reopened_signal() -> Result<(), String>
{
    use crate::Edit;
    use tiara_circuit::global_parameters::{GlobalParameterRow, GlobalParameters};
    use tiara_circuit::schematic_file::{GeneratorSignal, GeneratorSignalKind};

    let path = super::super::editor_tests::test_file("generator-edit.tsc")
        .map_err(|why| why.to_string())?;
    let exercise = || {
        let mut editor = Editor::default();
        let snapshot = editor.open(&native_example("analog/filter.tsc"))?;
        let id = snapshot
            .parts
            .iter()
            .find(|part| part.label == "Vin")
            .ok_or("Missing Vin")?
            .id;
        editor.sheet.set_global_parameters(GlobalParameters {
            rows: vec![GlobalParameterRow::new("Drive", "1.25", true)],
            objects: Vec::new(),
        });
        let before = editor.edit(Edit::Select {
            id: Some(id.number()),
        })?;
        let pending = editor.component_properties(id.number())?;
        assert_eq!(
            pending.generator_signal.as_ref().map(|signal| signal.kind),
            Some(GeneratorSignalKind::Sine)
        );
        let mut signal = GeneratorSignal {
            kind: GeneratorSignalKind::Cosine,
            values: vec!["2 * Missing".into(), "500".into(), "0".into()],
        };
        let error = editor
            .apply_component_properties_with_signal(
                &pending.session,
                "Would change".into(),
                "0.5".into(),
                Some(&signal),
            )
            .unwrap_err();
        for expected in ["Vin", "sinusoidal amplitude", "Missing"] {
            assert!(error.contains(expected), "{error}");
        }
        assert_eq!(editor.snapshot().parts, before.parts);
        signal.values[0] = "2 * Drive".into();
        let accepted = editor.apply_component_properties_with_signal(
            &pending.session,
            "Vin".into(),
            "0.5".into(),
            Some(&signal),
        )?;
        assert_eq!(editor.edit(Edit::Undo {})?.parts, before.parts);
        assert_eq!(editor.edit(Edit::Redo {})?.parts, accepted.parts);
        editor.save(&path)?;
        assert_eq!(editor.edit(Edit::Undo {})?.parts, before.parts);
        editor.save(&path)?;
        let original = Editor::default().open(&path)?;
        assert_eq!(original.parts, before.parts);
        assert_eq!(editor.edit(Edit::Redo {})?.parts, accepted.parts);
        editor.save(&path)?;

        let mut reopened = Editor::default();
        let saved = reopened.open(&path)?;
        assert_eq!(saved.parts, accepted.parts);
        assert_eq!(
            reopened.analysis_status().ac_nodal_frequency.as_deref(),
            Some("500")
        );
        reopened.edit(Edit::Select {
            id: Some(id.number()),
        })?;
        assert_eq!(
            reopened.component_properties(id.number())?.generator_signal,
            Some(signal)
        );
        let result = generator_transient(&mut reopened, "10m")?;
        let column = generator_excitation_column(&result)?;
        assert!(result.table.rows.len() > 2);
        for row in &result.table.rows {
            let angle = std::f64::consts::TAU * 500.0 * row[0];
            let expected = 2.5_f64.mul_add(angle.cos(), 0.5);
            assert!((row[column] - expected).abs() < 1e-12, "time {}", row[0]);
        }
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(path);
    result
}

#[test]
fn native_generator_expressions_follow_the_schematic_across_analyses_and_reopen()
-> Result<(), String> {
    use super::super::{NodalProbeTarget, NodalVoltageReading};
    use tiara_circuit::global_parameters::{GlobalParameterRow, GlobalParameters};

    let path = super::super::editor_tests::test_file("generator-expression.tsc")
        .map_err(|why| why.to_string())?;
    let exercise = || {
        let bytes = rc_with_generator_expressions(
            4,
            &[1.0, 200.0, -90.0],
            &["2 * Gain", "2 * Carrier", "Phase"],
        )?;
        std::fs::write(&path, bytes).map_err(|why| why.to_string())?;
        let parameters = |carrier| GlobalParameters {
            rows: vec![
                GlobalParameterRow::new("Gain", "3", true),
                GlobalParameterRow::new("Carrier", carrier, true),
                GlobalParameterRow::new("Phase", "30", true),
            ],
            objects: Vec::new(),
        };
        let mut editor = Editor::default();
        editor.open(&path)?;
        editor.sheet.set_global_parameters(parameters("200"));
        assert_eq!(
            editor.analysis_status().ac_nodal_frequency.as_deref(),
            Some("400")
        );

        let (output, omega_tau) = rc_output(&editor, 400.0)?;
        let ac = run(
            &mut editor,
            AnalysisRequest::AcNodal {
                frequency: "400".into(),
            },
        )?;
        let reading = editor.probe_nodal_voltage(&NodalProbeTarget {
            result_id: ac.id,
            at: output,
            wire: None,
            part: None,
        })?;
        let Some(NodalVoltageReading::Ac { reading, .. }) = reading else {
            return Err("Missing parameterized AC reading".into());
        };
        assert!((reading.peak - 6.0 / 1.0_f64.hypot(omega_tau)).abs() < 1e-8);
        assert!(
            (reading.relative_phase.ok_or("Missing relative phase")?
                + omega_tau.atan().to_degrees())
            .abs()
                < 1e-7
        );

        let phasor = run(&mut editor, AnalysisRequest::AcPhasor)?;
        let diagram = phasor
            .phasor_diagram
            .ok_or("Missing parameterized phasor diagram")?;
        assert_eq!(diagram.frequency.to_bits(), 400.0_f64.to_bits());

        editor.sheet.set_global_parameters(parameters("300"));
        editor.save(&path)?;
        editor.open(&path)?;
        assert_eq!(
            editor.analysis_status().ac_nodal_frequency.as_deref(),
            Some("600")
        );
        let transient = generator_transient(&mut editor, "10m")?;
        let column = generator_excitation_column(&transient)?;
        assert!(transient.table.rows.len() > 2);
        for row in &transient.table.rows {
            let angle = (std::f64::consts::TAU * 600.0).mul_add(row[0], 30.0_f64.to_radians());
            let expected = 6.0 * angle.sin();
            assert!((row[column] - expected).abs() < 1e-12, "time {}", row[0]);
        }

        editor
            .sheet
            .set_global_parameters(parameters("Carrier + 1"));
        let error = editor
            .prepare_analysis(AnalysisRequest::AcPhasor)
            .err()
            .ok_or("Cyclic frequency was accepted")?;
        for detail in ["Vin", "sinusoidal frequency", "Carrier"] {
            assert!(error.contains(detail), "{error}");
        }
        run(&mut editor, AnalysisRequest::OperatingPoint)?;
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(path);
    result
}

#[test]
fn native_generator_pulse_uses_the_bound_amplitude_and_width() -> Result<(), String> {
    use tiara_circuit::global_parameters::{GlobalParameterRow, GlobalParameters};

    let path = super::super::editor_tests::test_file("generator-pulse-expression.tsc")
        .map_err(|why| why.to_string())?;
    let exercise = || {
        let bytes = rc_with_generator_expressions(1, &[1.0, 1e-6], &["PulseAmp", "-Width"])?;
        std::fs::write(&path, bytes).map_err(|why| why.to_string())?;
        let mut editor = Editor::default();
        editor.open(&path)?;
        editor.sheet.set_global_parameters(GlobalParameters {
            rows: vec![
                GlobalParameterRow::new("PulseAmp", "2.5", true),
                GlobalParameterRow::new("Width", "4u", true),
            ],
            objects: Vec::new(),
        });
        let pulse = generator_transient(&mut editor, "20u")?;
        assert_eq!(pulse.engine, "Built-in solver");
        let column = generator_excitation_column(&pulse)?;
        assert!(pulse.table.rows.iter().any(|row| row[0] > 4e-6));
        assert!(
            pulse
                .table
                .rows
                .iter()
                .any(|row| row[0] > 0.0 && row[0] < 4e-6)
        );
        for row in &pulse.table.rows {
            // Zero-initial-value analysis displays the applied level at t=0.
            let expected = if (0.0..4e-6).contains(&row[0]) {
                2.5
            } else {
                0.0
            };
            assert!(
                (row[column] - expected).abs() < 1e-12,
                "time {}: expected {expected}, found {}",
                row[0],
                row[column]
            );
        }
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(path);
    result
}

fn generator_transient(editor: &mut Editor, end: &str) -> Result<AnalysisRun, String> {
    let settings = TransientSettings {
        start_display: "0".into(),
        end_display: end.into(),
        draw_excitation: true,
        starting_point: StartingPoint::ZeroInitialValues,
        ..editor.native_transient_settings()?
    };
    run(editor, AnalysisRequest::Transient { settings })
}

fn generator_excitation_column(result: &AnalysisRun) -> Result<usize, String> {
    result
        .table
        .columns
        .iter()
        .position(|name| name == "Excitation V(Vin)")
        .ok_or_else(|| "Missing Vin excitation trace".into())
}

#[test]
fn native_pwl_generator_solves_a_triangle_with_edited_dc_bias() -> Result<(), String> {
    let mut editor = Editor::default();
    let snapshot = editor.open(&native_example("analog/ramp.tsc"))?;
    let part = snapshot
        .parts
        .iter()
        .find(|part| part.label == "VG1")
        .ok_or("Missing PWL generator")?;
    let id = part.id.number();
    editor.edit(crate::Edit::Value {
        id,
        value: "0.3".into(),
    })?;
    let result = generator_transient(&mut editor, "3.5m")?;
    assert_eq!(result.engine, "Built-in solver");
    let column = result
        .table
        .columns
        .iter()
        .position(|name| name.starts_with("Excitation "))
        .ok_or("Missing PWL excitation column")?;
    assert!(result.table.rows.iter().any(|row| row[0] > 0.003));
    for row in &result.table.rows {
        let fraction = (row[0] / 0.001).fract();
        let normalized = if row[0] >= 0.003 {
            0.0
        } else if fraction < 0.25 {
            fraction * 4.0
        } else if fraction < 0.75 {
            fraction.mul_add(-4.0, 2.0)
        } else {
            fraction.mul_add(4.0, -4.0)
        };
        let expected = normalized.mul_add(0.001, 0.3);
        assert!(
            (row[column] - expected).abs() < 1e-12,
            "time {}, value {}",
            row[0],
            row[column]
        );
    }
    Ok(())
}

#[test]
fn native_pwl_generator_repeats_a_shifted_owned_signal_and_names_bad_rows() -> Result<(), String> {
    let path = super::super::editor_tests::test_file("generator-pwl-repeat.tsc")
        .map_err(|why| why.to_string())?;
    let exercise = || {
        let rows = [
            "TIME_SCALE_FACTOR=0.0009765625",
            "0 0",
            "0.5 1",
            "REPEAT FOREVER (0.5,2) (0.5,3) (1,1) ENDREPEAT",
        ];
        let mut editor = Editor::default();
        std::fs::write(&path, native_pwl_with_rows(&rows)?).map_err(|why| why.to_string())?;
        editor.open(&path)?;
        let result = generator_transient(&mut editor, "3.90625m")?;
        assert_eq!(result.engine, "Built-in solver");
        let column = result
            .table
            .columns
            .iter()
            .position(|name| name.starts_with("Excitation "))
            .ok_or("Missing PWL excitation column")?;
        assert!(result.table.rows.iter().any(|row| row[0] > 3e-3));
        for row in &result.table.rows {
            let time = row[0] * 1024.0;
            let expected = if time < 1.0 {
                time * 2.0
            } else {
                let phase = time.fract();
                if phase < 0.5 {
                    phase.mul_add(2.0, 2.0)
                } else {
                    phase.mul_add(-4.0, 5.0)
                }
            };
            assert!(
                (row[column] - expected).abs() < 1e-10,
                "time {}, value {}",
                row[0],
                row[column]
            );
        }
        std::fs::write(&path, native_pwl_with_rows(&["0 0", "10m 1", "1m 2"])?)
            .map_err(|why| why.to_string())?;
        editor.open(&path)?;
        let error = generator_transient(&mut editor, "2m")
            .err()
            .ok_or("Decreasing times were accepted")?;
        assert!(
            error.contains("VG1") && error.contains("piecewise-linear signal"),
            "{error}"
        );
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(path);
    result
}

fn native_pwl_with_rows(rows: &[&str]) -> Result<Vec<u8>, String> {
    let mut list = vec![9, 0, 0, 0, 0];
    list.extend(
        u32::try_from(rows.len())
            .map_err(|why| why.to_string())?
            .to_le_bytes(),
    );
    for row in rows {
        list.push(u8::try_from(row.len() + 1).map_err(|why| why.to_string())?);
        list.extend_from_slice(row.as_bytes());
        list.push(0);
        list.extend_from_slice(&0_u32.to_le_bytes());
    }
    replace_triangle_signal(list)
}

fn replace_triangle_signal(signal: Vec<u8>) -> Result<Vec<u8>, String> {
    use std::io::Cursor;
    use tiara_circuit::obss::Container;

    let (mut bytes, mut inner) = native_test_payload(&native_example("analog/ramp.tsc"))?;
    let record = Container::open(Cursor::new(&inner))
        .and_then(|mut container| container.find(0x0211))
        .map_err(|why| why.to_string())?
        .ok_or("Missing native generator record")?;
    let start = usize::try_from(record.data_at).map_err(|why| why.to_string())?;
    let length = record.size as usize;
    let first = b"TIME_SCALE_FACTOR=1\0";
    let at = start
        + inner[start..start + length]
            .windows(first.len())
            .position(|candidate| candidate == first)
            .ok_or("Missing known PWL scale field")?;
    // The verified fixture has a 32-bit line count followed by the first
    // length-prefixed ANSI row and its 32-bit object index.
    let count_at = at - 5;
    let count = u32::from_le_bytes(
        inner[count_at..count_at + 4]
            .try_into()
            .map_err(|_| "Missing PWL row count")?,
    );
    let mut end = at - 1;
    for _ in 0..count {
        end += 1 + usize::from(inner[end]) + 4;
    }
    let mode_at = count_at - 5;
    let updated =
        u32::try_from(length - (end - mode_at) + signal.len()).map_err(|why| why.to_string())?;
    inner[start - 4..start].copy_from_slice(&updated.to_le_bytes());
    inner.splice(mode_at..end, signal);
    bytes.extend_from_slice(&inner[11..]);
    Ok(bytes)
}

#[path = "analysis/signal_apply_tests.rs"]
mod signal_apply_tests;
#[path = "analysis/wav_editor_tests.rs"]
mod wav_editor_tests;
#[path = "analysis/wav_tests.rs"]
mod wav_tests;

#[path = "analysis/noise_source_tests.rs"]
mod noise_source_tests;

#[path = "analysis/program_source_tests.rs"]
mod program_source_tests;

#[path = "analysis/pwl_file_tests.rs"]
mod pwl_file_tests;

#[path = "analysis/pwl_editor_tests.rs"]
mod pwl_editor_tests;

#[test]
fn native_general_waveform_runs_and_repeats_after_the_initial_shift() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&native_example("analog/general.tsc"))?;
    // Isolate the original generator from the Verilog-A macro and keep R1 as its load.
    let document = editor.sheet.document();
    let macro_id = document
        .parts()
        .iter()
        .find(|part| document.native_component_class(part.id) == Some(0x023a))
        .ok_or("Missing Verilog-A macro")?
        .id;
    editor.edit(crate::Edit::Select {
        id: Some(macro_id.number()),
    })?;
    editor.edit(crate::Edit::Delete {})?;
    let document = editor.sheet.document();
    let return_pin = document
        .parts()
        .iter()
        .find(|part| part.label == "R1")
        .and_then(|part| part.pin_places().into_iter().find(|(name, _)| *name == "2"))
        .ok_or("Missing resistor return pin")?
        .1;
    let ground = document
        .parts()
        .iter()
        .find(|part| part.kind == "GND")
        .and_then(|part| part.pin_places().first().map(|(_, point)| *point))
        .ok_or("Missing ground terminal")?;
    editor.edit(crate::Edit::Wire {
        from: return_pin,
        to: ground,
    })?;
    let settings = TransientSettings {
        start_display: "0".into(),
        end_display: "50u".into(),
        draw_excitation: true,
        ..editor.native_transient_settings()?
    };
    let result = run(&mut editor, AnalysisRequest::Transient { settings })?;
    assert_eq!(result.engine, "Built-in solver");
    let column = result
        .table
        .columns
        .iter()
        .position(|name| name == "Excitation V(VG)")
        .ok_or("Missing general waveform trace")?;
    for (time, value) in [(0.5e-6_f64, 0.0), (5e-6, 1.0), (15e-6, 0.0), (36e-6, 1.0)] {
        let row = result
            .table
            .rows
            .iter()
            .min_by(|a, b| (a[0] - time).abs().total_cmp(&(b[0] - time).abs()))
            .ok_or("Missing transient sample")?;
        assert!((row[column] - value).abs() < 1e-12, "time {}", row[0]);
    }
    let repeated = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(repeated.table.rows, result.table.rows);
    assert_eq!(repeated.table.columns, result.table.columns);
    Ok(())
}

#[test]
fn native_pulse_circuit_runs_and_repeats_with_its_edited_dc_bias() -> Result<(), String> {
    let mut editor = Editor::default();
    let snapshot = editor.open(&native_example("analog/pulse-load.tsc"))?;
    let generator = snapshot
        .parts
        .iter()
        .find(|part| part.kind == "VG")
        .ok_or("Missing pulse generator")?;
    editor.edit(crate::Edit::Value {
        id: generator.id.number(),
        value: "-2".into(),
    })?;
    let settings = TransientSettings {
        end_display: "20u".into(),
        ..editor.native_transient_settings()?
    };
    let pulse = run(&mut editor, AnalysisRequest::Transient { settings })?;
    assert_eq!(pulse.engine, "Built-in solver");
    let column = pulse
        .table
        .columns
        .iter()
        .position(|name| name == "Excitation V(V_Source)")
        .ok_or("Missing pulse trace")?;
    assert!(pulse.table.rows.len() > 2);
    for row in &pulse.table.rows {
        let expected = if row[0] > 0.0 && row[0] < 10e-6 {
            -1.0
        } else {
            -2.0
        };
        assert!((row[column] - expected).abs() < 1e-12, "time {}", row[0]);
    }
    let repeated = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(repeated.table.columns, pulse.table.columns);
    assert_eq!(repeated.table.rows, pulse.table.rows);
    Ok(())
}

#[test]
fn native_euler_transient_publishes_and_repeats_the_response_of_the_current_revision()
-> Result<(), String> {
    let mut editor = Editor::default();
    let snapshot = editor.open(&native_example("analog/step.tsc"))?;
    let generator = snapshot
        .parts
        .iter()
        .find(|part| part.kind == "VG")
        .ok_or("Missing generator")?;
    let output = spice_netlist::node_at(editor.sheet.document(), Point::new(28, 20))
        .ok_or("Missing resistor output node")?;
    let column = format!("V({output})");
    let settings = editor.native_transient_settings()?;
    let first = editor.prepare_analysis(AnalysisRequest::Transient {
        settings: settings.clone(),
    })?;
    assert!(!editor.analysis_status().can_repeat);
    let pages = first.execute_pages()?;
    let original = editor
        .finish_analysis_pages(&first, pages)?
        .ok_or("Missing transient result")?;
    check_euler_step(&original, &column, 0.0, 0.0);
    let marker = snapshot
        .notes
        .iter()
        .find(|note| note.kind == tiara_circuit::schematic_document::NoteKind::Output)
        .ok_or("Missing Euler output marker")?;
    assert!(marker.text.is_empty(), "{marker:?}");
    assert_eq!(
        original
            .table
            .columns
            .iter()
            .filter(|name| **name == column)
            .count(),
        1
    );
    assert_eq!(original.table.rows.len(), 1001);
    assert!(original.table.rows[0][0].abs() < 1e-15);
    assert!(editor.analysis_status().can_repeat);
    assert!(!editor.sheet.document().is_modified());

    let pending = editor.prepare_analysis(AnalysisRequest::Transient {
        settings: TransientSettings {
            end_display: "10u".into(),
            ..settings.clone()
        },
    })?;
    let stale_pages = pending.execute_pages()?;
    editor.edit(crate::Edit::Value {
        id: generator.id.number(),
        value: "2".into(),
    })?;
    let stale = editor
        .finish_analysis_pages(&pending, stale_pages)
        .unwrap_err();
    assert!(stale.contains("circuit changed during analysis"), "{stale}");
    assert_eq!(editor.analysis_status().result.unwrap().id, original.id);
    assert_eq!(editor.native_transient_settings()?, settings);

    let repeated = editor.prepare_analysis(AnalysisRequest::Repeat)?;
    let Plan::Transient { analysis, .. } = &repeated.plan else {
        return Err("Repeat lost the native transient request".into());
    };
    assert_eq!(analysis.transient_integration(), settings.integration);
    let pages = repeated.execute_pages()?;
    let current = editor
        .finish_analysis_pages(&repeated, pages)?
        .ok_or("Missing repeated transient")?;
    check_euler_step(&current, &column, 2.0, 2.0);
    assert!((current.table.rows.last().unwrap()[0] - 20e-6).abs() < 1e-15);
    assert_eq!(editor.analysis_status().pages.len(), 2);

    editor.sheet.set_marker_label(marker.id, "Load:1".into())?;
    let override_settings = TransientSettings {
        start_display: "2u".into(),
        end_display: "12u".into(),
        starting_point: StartingPoint::ZeroInitialValues,
        ..settings
    };
    let displayed = run(
        &mut editor,
        AnalysisRequest::Transient {
            settings: override_settings.clone(),
        },
    )?;
    assert!((displayed.table.rows[0][0] - 2e-6).abs() < 1e-15);
    assert!((displayed.table.rows.last().unwrap()[0] - 12e-6).abs() < 1e-15);
    check_euler_step(&displayed, &column, 2.0, 0.0);
    check_euler_step(&displayed, "Load:1", 2.0, 0.0);
    assert_eq!(editor.native_transient_settings()?, override_settings);

    editor.open(&native_example("analog/legacy.tsc"))?;
    let settings = editor.native_transient_settings()?;
    assert_eq!(settings.end_display, "2m");
    assert!(!editor.analysis_status().can_repeat);
    Ok(())
}

#[test]
fn accepted_native_transient_setup_is_undoable_and_restored_after_save() -> Result<(), String> {
    use super::super::editor_tests::test_file;
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};

    let source = native_example("analog/step.tsc");
    let target = test_file("transient-setup.tsc").map_err(|error| error.to_string())?;
    let mut editor = Editor::default();
    editor.open(&source)?;
    let original = editor.native_transient_settings()?;
    let settings = TransientSettings {
        start_display: "2u".into(),
        end_display: "30u".into(),
        starting_point: StartingPoint::ZeroInitialValues,
        draw_excitation: false,
        integration: Some(TransientIntegration {
            method: TransientIntegrationMethod::Trapezoidal,
            order: 1,
        }),
        max_step: None,
        ..original
    };
    let request = AnalysisRequest::Transient {
        settings: settings.clone(),
    };
    drop(editor.prepare_analysis(request.clone())?);
    assert!(!editor.save(&target)?.modified);
    assert_eq!(
        std::fs::read(&target).map_err(|error| error.to_string())?,
        std::fs::read(&source).map_err(|error| error.to_string())?
    );

    let result = run(&mut editor, request)?;
    assert!((result.table.rows.last().unwrap()[0] - 30e-6).abs() < 1e-15);
    assert!(
        result
            .table
            .columns
            .iter()
            .all(|name| !name.starts_with("Excitation "))
    );
    assert!(editor.snapshot().modified);
    assert!(!editor.edit(crate::Edit::Undo {})?.modified);
    assert_eq!(editor.native_transient_settings()?, original);
    assert!(editor.edit(crate::Edit::Redo {})?.modified);
    assert!(!editor.save(&target)?.modified);

    let mut reopened = Editor::default();
    assert!(!reopened.open(&target)?.modified);
    assert_eq!(reopened.native_transient_settings()?, settings);
    assert!(editor.edit(crate::Edit::Undo {})?.modified);
    assert!(!editor.save(&target)?.modified);
    reopened.open(&target)?;
    assert_eq!(reopened.native_transient_settings()?, original);
    std::fs::remove_file(target).map_err(|error| error.to_string())
}

#[test]
fn native_saved_timestep_caps_transient_repeat_and_fourier_sourcing() -> Result<(), String> {
    use std::io::Cursor;
    use tiara_circuit::obss::Container;
    use tiara_circuit::spice_netlist::TransientInitialState;

    let source = native_example("analog/step.tsc");
    let path = super::super::editor_tests::test_file("maximum-timestep.tsc")
        .map_err(|why| why.to_string())?;
    let exercise = || {
        let (mut bytes, mut payload) = native_test_payload(&source)?;
        let record = Container::open(Cursor::new(&payload))
            .and_then(|mut container| container.find(0xf28c))
            .map_err(|why| why.to_string())?
            .ok_or("Missing native Analysis Parameters")?;
        assert!(record.sub >= 0x15);
        let at = usize::try_from(record.data_at).map_err(|why| why.to_string())? + 176;
        assert_eq!(&payload[at..at + 8], &1e10_f64.to_le_bytes());
        payload[at..at + 8].copy_from_slice(&5e-9_f64.to_le_bytes());
        bytes.extend_from_slice(&payload[11..]);
        std::fs::write(&path, bytes).map_err(|why| why.to_string())?;

        let mut editor = Editor::default();
        let settings = TransientSettings {
            end_display: "20u".into(),
            draw_excitation: false,
            starting_point: StartingPoint::ZeroInitialValues,
            ..TransientSettings::default()
        };
        let request = AnalysisRequest::Transient { settings };
        editor.open(&source)?;
        let default = run(&mut editor, request.clone())?;
        editor.open(&path)?;
        assert!(!editor.analysis_status().can_repeat);
        let capped = run(&mut editor, request.clone())?;
        let node = spice_netlist::node_at(editor.sheet.document(), Point::new(28, 20))
            .ok_or("Missing EULER output node")?;
        let column = capped
            .table
            .columns
            .iter()
            .position(|name| name == &format!("V({node})"))
            .ok_or("Missing EULER output samples")?;
        assert_eq!(capped.table.rows.len(), 1001);
        for (index, row) in capped.table.rows.iter().enumerate() {
            let expected = f64::from(u32::try_from(index).unwrap()) * 20e-9;
            assert!((row[0] - expected).abs() < 1e-16);
        }
        // A 1 V step into the 1 mH / 1 kΩ branch has a 1 µs time constant.
        // One 20 ns backward Euler update differs from four 5 ns updates.
        let coarse = 1.0 - 1.02_f64.recip();
        let fine = 1.0 - 1.005_f64.powi(-4);
        assert!((default.table.rows[1][column] - coarse).abs() < 1e-11);
        assert!((capped.table.rows[1][column] - fine).abs() < 1e-11);
        assert_eq!(
            run(&mut editor, AnalysisRequest::Repeat)?.table.rows,
            capped.table.rows
        );

        let AnalysisRequest::Transient { mut settings } = request else {
            unreachable!()
        };
        settings.max_step = Some("2n".into());
        let finer = run(&mut editor, AnalysisRequest::Transient { settings })?;
        let expected = 1.0 - 1.002_f64.powi(-10);
        assert!((finer.table.rows[1][column] - expected).abs() < 1e-11);
        assert_eq!(
            run(&mut editor, AnalysisRequest::Repeat)?.table.rows,
            finer.table.rows
        );

        // A per-run override must leave the saved 5 ns circuit parameter intact.
        let fourier_source = editor
            .prepare_fourier_transient(Analysis::TransientConfigured {
                step: "20n".into(),
                stop: "20u".into(),
                start: "0".into(),
                max_step: None,
                initial_state: TransientInitialState::Zero,
                integration: None,
            })?
            .execute()?;
        assert!((fourier_source.table.rows[1][column] - fine).abs() < 1e-11);
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(path);
    result
}

fn accept_grid_maximum_timestep(editor: &mut Editor, maximum: &str) -> Result<(), String> {
    accept_grid_edit(editor, 23, maximum)
}

fn accept_grid_edit(editor: &mut Editor, slot: u64, text: &str) -> Result<(), String> {
    let dialog =
        serde_json::to_value(editor.open_analysis_parameters()?).map_err(|why| why.to_string())?;
    let session = dialog["session"]
        .as_str()
        .ok_or("Missing parameter session")?;
    let rows = dialog["rows"]
        .as_array()
        .ok_or("Missing parameter values")?;
    let values = rows
        .iter()
        .map(|row| {
            if row["slot"].as_u64() == Some(slot) {
                return Ok(text.to_owned());
            }
            row["value"]
                .as_str()
                .map(str::to_owned)
                .ok_or("Missing parameter value")
        })
        .collect::<Result<Vec<_>, _>>()?;
    editor.change_analysis_parameters(
        session,
        crate::AnalysisParameterAction::Accept {
            values,
            description: "Grid simulation test".into(),
            restore_defaults: false,
        },
    )
}

#[test]
fn accepted_shunt_is_owned_by_the_circuit_and_captured_in_each_request() -> Result<(), String> {
    let mut first = Editor::default();
    let mut second = Editor::default();
    first.example();
    second.example();
    let node = spice_netlist::node_at(first.sheet.document(), Point::new(44, 12))
        .ok_or("Missing divider output")?;
    let voltage = |run: &AnalysisRun| {
        let column = run
            .table
            .columns
            .iter()
            .position(|name| name == &format!("V({node})"))
            .unwrap();
        run.table.rows[0][column]
    };
    let original = first.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    accept_grid_edit(&mut first, 30, "1m")?;
    let loaded = first.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let dialog = serde_json::to_value(first.open_analysis_parameters()?).unwrap();
    first.change_analysis_parameters(
        dialog["session"].as_str().unwrap(),
        crate::AnalysisParameterAction::Cancel,
    )?;
    let retained = first.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    accept_grid_edit(&mut first, 30, "2m")?;
    let latest = first.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let other = second.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    for (prepared, shunt) in [
        (original, 0.0),
        (loaded, 0.001),
        (retained, 0.001),
        (latest, 0.002),
        (other, 0.0),
    ] {
        let expected = 10.0 / 1000.0_f64.mul_add(shunt, 2.0);
        assert!((voltage(&prepared.execute()?) - expected).abs() < 1e-10);
    }
    accept_grid_edit(&mut first, 1, "35")?;
    let error = first
        .prepare_analysis(AnalysisRequest::OperatingPoint)
        .err()
        .ok_or("Unsupported temperature ignored")?;
    assert!(error.contains("Temperature of environment") && error.contains("35"));
    Ok(())
}

#[test]
fn accepted_native_grid_temperature_applies_to_the_saved_divider() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&native_example("analog/divider.tsc"))?;
    accept_grid_edit(&mut editor, 1, "35")?;
    let node = spice_netlist::node_at(editor.sheet.document(), Point::new(22, 12))
        .ok_or("Missing native divider output")?;
    let warm = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let column = warm
        .table
        .columns
        .iter()
        .position(|name| name == &format!("V({node})"))
        .ok_or("Missing native divider voltage")?;
    // Both resistors have zero temperature coefficients.
    let expected = 10.0 * 8.0 / (2.0 + 8.0);
    assert!((warm.table.rows[0][column] - expected).abs() < 1e-10);
    Ok(())
}

#[test]
fn accepted_native_grid_timestep_owns_repeat_and_survives_tsc_reopen() -> Result<(), String> {
    use tiara_circuit::spice_netlist::TransientInitialState;

    let source = native_example("analog/step.tsc");
    let target = super::super::editor_tests::test_file("edited-timestep.tsc")
        .map_err(|why| why.to_string())?;
    let exercise = || {
        let mut editor = Editor::default();
        editor.open(&source)?;
        let request = AnalysisRequest::Transient {
            settings: TransientSettings {
                end_display: "20u".into(),
                draw_excitation: false,
                starting_point: StartingPoint::ZeroInitialValues,
                ..TransientSettings::default()
            },
        };
        let previous = run(&mut editor, request.clone())?;
        let stale = editor.prepare_analysis(AnalysisRequest::Repeat)?;
        accept_grid_maximum_timestep(&mut editor, "5n")?;
        assert!(editor.snapshot().modified);
        let old_pages = stale.execute_pages()?;
        assert!(
            editor
                .finish_analysis_pages(&stale, old_pages)
                .unwrap_err()
                .contains("changed during analysis")
        );
        assert_eq!(editor.analysis_status().result.unwrap().id, previous.id);
        let capped = run(&mut editor, AnalysisRequest::Repeat)?;
        let node = spice_netlist::node_at(editor.sheet.document(), Point::new(28, 20))
            .ok_or("Missing EULER output")?;
        let column = capped
            .table
            .columns
            .iter()
            .position(|name| name == &format!("V({node})"))
            .ok_or("Missing EULER samples")?;
        let coarse = 1.0 - 1.02_f64.recip();
        let fine = 1.0 - 1.005_f64.powi(-4);
        assert!((previous.table.rows[1][column] - coarse).abs() < 1e-11);
        assert!((capped.table.rows[1][column] - fine).abs() < 1e-11);

        assert!(!editor.save(&target)?.modified);
        editor.open(&target)?;
        assert_eq!(run(&mut editor, request)?.table.rows, capped.table.rows);
        let source = editor
            .prepare_fourier_transient(Analysis::TransientConfigured {
                step: "20n".into(),
                stop: "20u".into(),
                start: "0".into(),
                max_step: None,
                initial_state: TransientInitialState::Zero,
                integration: None,
            })?
            .execute()?;
        assert!((source.table.rows[1][column] - fine).abs() < 1e-11);
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(target);
    result
}

#[test]
fn accepted_draft_grid_timestep_drives_the_rc_transient_and_survives_tsm_reopen()
-> Result<(), String> {
    let target = super::super::editor_tests::test_file("edited-timestep.tsm")
        .map_err(|why| why.to_string())?;
    let exercise = || {
        let mut editor = Editor::default();
        editor.example();
        editor.sheet.place_pinned_with_value(
            "C",
            Point::new(44, 20),
            vec![
                Pin::new("1", Point::new(0, 0)),
                Pin::new("2", Point::new(0, 6)),
            ],
            "1u",
        );
        let request = AnalysisRequest::Transient {
            settings: TransientSettings {
                end_display: "10m".into(),
                draw_excitation: false,
                starting_point: StartingPoint::ZeroInitialValues,
                ..TransientSettings::default()
            },
        };
        let original = run(&mut editor, request.clone())?;
        accept_grid_maximum_timestep(&mut editor, "2u")?;
        let capped = run(&mut editor, AnalysisRequest::Repeat)?;
        let column = capped
            .table
            .columns
            .iter()
            .position(|name| name == "V(2)")
            .ok_or("Missing RC samples")?;
        // The capacitor sees 5 V through 500 Ω. Five 2 µs steps fit one 10 µs output interval.
        let coarse = 5.0 * (1.0 - 1.02_f64.recip());
        let fine = 5.0 * (1.0 - 1.004_f64.powi(-5));
        assert!((original.table.rows[1][column] - coarse).abs() < 1e-10);
        assert!((capped.table.rows[1][column] - fine).abs() < 1e-10);
        editor.save(&target)?;
        editor.open(&target)?;
        assert_eq!(run(&mut editor, request)?.table.rows, capped.table.rows);
        Ok(())
    };
    let result = exercise();
    let _ = std::fs::remove_file(target);
    result
}

#[test]
fn native_dc_preflight_names_unsupported_components_without_recording_a_repeat()
-> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&native_example("analog/unsupported.tsc"))?;
    let error = editor
        .prepare_analysis(AnalysisRequest::OperatingPoint)
        .unwrap_err();
    assert!(error.contains("class 0x020D"), "{error}");
    assert!(!editor.analysis_status().can_repeat);
    assert!(editor.analysis_status().result.is_none());
    Ok(())
}

#[test]
fn saved_parameter_steps_solve_and_repeat_the_native_rlc_operating_points() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&native_example("analog/rlc.tsc"))?;
    let prepared = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let pages = prepared.execute_pages()?;
    assert_eq!(pages.len(), 3);
    assert!(pages.iter().all(|page| page.domain == "point"));
    editor.finish_analysis_pages(&prepared, pages)?;
    assert_eq!(
        editor
            .prepare_analysis(AnalysisRequest::Repeat)?
            .execute_pages()?
            .len(),
        3
    );
    Ok(())
}

#[test]
fn saved_parameter_steps_use_the_native_rlc_drive_for_ac_and_transient() -> Result<(), String> {
    use tiara_circuit::schematic_file::{GeneratorSignal, GeneratorSignalKind};

    let mut editor = Editor::default();
    editor.open(&native_example("analog/rlc.tsc"))?;
    let source = editor.sheet.part_called("Source").ok_or("Missing source")?;
    let signal = GeneratorSignal {
        kind: GeneratorSignalKind::Sine,
        values: vec!["2".into(), "100000".into(), "0".into()],
    };
    assert!(editor.sheet.set_properties_with_signal(
        source,
        "Source".into(),
        "0".into(),
        Some(&signal)
    )?);
    let output = spice_netlist::node_at(editor.sheet.document(), Point::new(33, 19)).unwrap();
    let column_name = format!("V({output})");
    let ac = editor
        .prepare_analysis(AnalysisRequest::AcNodal {
            frequency: "100k".into(),
        })?
        .execute_pages()?;
    assert_eq!(ac.len(), 3);
    let omega = std::f64::consts::TAU * 100_000.0;
    for (page, r) in ac.iter().zip([100.0, 600.0, 1100.0]) {
        let column = page
            .table
            .columns
            .iter()
            .position(|name| name == &column_name)
            .unwrap();
        let denominator = (omega.powi(2) * 1e-3)
            .mul_add(-1e-9, 1.0)
            .hypot(omega * r * 1e-9);
        let expected = std::f64::consts::SQRT_2 / denominator;
        assert!((page.table.rows[0][column] - expected).abs() < 1e-8);
    }
    let transient = editor
        .prepare_analysis(AnalysisRequest::Transient {
            settings: TransientSettings::default(),
        })?
        .execute_pages()?;
    assert_eq!(transient.len(), 3);
    for page in &transient {
        let excitation = page
            .table
            .columns
            .iter()
            .position(|name| name == "Excitation V(V_Source)")
            .ok_or("Missing source waveform")?;
        assert!(page.table.rows.len() > 1);
        for row in &page.table.rows {
            let expected = 2.0 * (omega * row[0]).sin();
            assert!((row[excitation] - expected).abs() < 1e-9);
        }
    }
    Ok(())
}

fn stepped_divider(plan: Plan) -> PreparedAnalysis {
    let editor = Editor::default();
    let mut prepared = editor.capture_plan(plan, "Divider", Netlist::default());
    prepared.native_cases = Some(
        [1000, 3000]
            .into_iter()
            .map(|ohms| {
                (
                    format!("R1 = {ohms}"),
                    Netlist {
                        lines: vec![
                            "Vdrive 1 0 DC 8 AC 6".into(),
                            format!("R1 1 2 {ohms}"),
                            "R2 2 0 1k".into(),
                        ],
                        ..Netlist::default()
                    },
                )
            })
            .collect(),
    );
    prepared
}

#[test]
fn saved_parameter_steps_solve_each_dc_ac_and_transient_deck() -> Result<(), String> {
    for (plan, drive) in [
        (Plan::Single(Analysis::OperatingPoint), 8.0),
        (
            Plan::AcNodal {
                analysis: ac_nodal_request("1k")?,
                frequency: "1k".into(),
            },
            6.0,
        ),
        (
            Plan::Transient {
                analysis: TransientSettings::default().request()?,
                draw_excitation: false,
                outputs: Vec::new(),
            },
            8.0,
        ),
    ] {
        let prepared = stepped_divider(plan);
        assert!(prepared.execute().is_err());
        let pages = prepared.execute_pages()?;
        assert_eq!(pages.len(), 2);
        assert_ne!(pages[0].id, pages[1].id);
        for (page, r) in pages.iter().zip([1000, 3000]) {
            assert_eq!(page.title, format!("Divider · R1 = {r}"));
            assert_eq!(page.engine, "Built-in solver");
            let column = page
                .table
                .columns
                .iter()
                .position(|name| name == "V(2)")
                .unwrap();
            let expected = drive * 1000.0 / (f64::from(r) + 1000.0);
            assert!(!page.table.rows.is_empty());
            for row in &page.table.rows {
                assert!((row[column] - expected).abs() < 1e-10, "{row:?}");
            }
            if page.domain == "point" {
                assert!((page.nodal.currents["VDRIVE"].0 + expected / 1000.0).abs() < 1e-12);
            }
        }
    }
    Ok(())
}

#[test]
fn saved_parameter_steps_name_a_later_failure_without_partial_results() {
    let mut prepared = stepped_divider(Plan::Single(Analysis::OperatingPoint));
    let cases = prepared.native_cases.as_mut().unwrap();
    cases[1].1.lines.push("Xbad 1 0 unknown".into());
    let error = prepared
        .execute_cases(prepared.native_cases.as_ref().unwrap(), |_, _| {
            Err("rejected".into())
        })
        .unwrap_err();
    assert_eq!(error, "R1 = 3000: rejected");
}

#[test]
fn temperature_analysis_routes_temp_to_fallback_and_repeats_without_replacing_other_settings()
-> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let before = editor.analysis_settings.clone();
    let source = serde_json::to_value(editor.snapshot()).unwrap();
    let settings = tiara_simulation::analysis_request::TemperatureSettings {
        start: "0".into(),
        end: "100".into(),
        points: "11".into(),
    };
    let prepared = editor.prepare_analysis(AnalysisRequest::Temperature {
        settings: settings.clone(),
    })?;
    let result = prepared.execute_with_fallback(|netlist, reason| {
        assert_eq!(reason, "TEMP is beyond the built-in solver");
        assert_eq!(
            netlist.asking.as_ref().unwrap().directive(),
            ".DC TEMP 0 100 10"
        );
        Ok(Table {
            columns: vec!["TEMP".into(), "V(1)".into()],
            rows: vec![vec![0.0, 2.5], vec![100.0, 2.5]],
        })
    })?;
    assert_eq!(result.title, "Temperature Analysis");
    assert_eq!(result.domain, "sweep");
    assert_eq!(result.engine, "External simulator");
    editor.finish_analysis(&prepared, result)?;
    let mut expected = before;
    expected.temperature = settings;
    assert_eq!(editor.analysis_settings, expected);
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), source);
    let repeated = editor.prepare_analysis(AnalysisRequest::Repeat)?;
    assert_eq!(repeated.title, "Temperature Analysis");
    assert!(
        matches!(&repeated.plan, Plan::Single(Analysis::DcSweep { source, .. }) if source == "TEMP")
    );
    Ok(())
}

#[test]
fn temperature_analysis_invalid_input_and_external_refusal_preserve_previous_results()
-> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let before = serde_json::to_value(editor.analysis_status()).unwrap();
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::Temperature {
                settings: tiara_simulation::analysis_request::TemperatureSettings {
                    points: "1".into(),
                    ..Default::default()
                }
            })
            .is_err()
    );
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        before
    );
    let prepared = editor.prepare_analysis(AnalysisRequest::Temperature {
        settings: TemperatureSettings::default(),
    })?;
    let previous = serde_json::to_value(editor.analysis_status().result).unwrap();
    assert_eq!(
        prepared
            .execute_with_fallback(|_, _| Err("No temperature engine".into()))
            .unwrap_err(),
        "No temperature engine"
    );
    assert_eq!(
        serde_json::to_value(editor.analysis_status().result).unwrap(),
        previous
    );
    Ok(())
}

#[test]
fn temperature_analysis_settings_belong_to_the_source_document() -> Result<(), String> {
    let mut workspace = crate::Workspace::default();
    let first = workspace.new_document(true).document_id;
    workspace
        .active_mut()
        .prepare_analysis(AnalysisRequest::Temperature {
            settings: tiara_simulation::analysis_request::TemperatureSettings {
                start: "-40".into(),
                end: "125".into(),
                points: "12".into(),
            },
        })?;
    workspace.new_document(true);
    assert_eq!(
        workspace.active_mut().analysis_settings.temperature,
        TemperatureSettings::default()
    );
    workspace.activate(&first)?;
    assert_eq!(
        workspace.active_mut().analysis_settings.temperature.start,
        "-40"
    );
    assert_eq!(
        workspace.active_mut().analysis_settings.temperature.end,
        "125"
    );
    Ok(())
}

#[test]
fn unknown_pin_geometry_is_refused_before_preparing_a_new_analysis() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let previous = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let id = editor.sheet.place("R", Point::new(44, 20));
    editor.sheet.set_value(id, "1k");
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let error = editor
        .prepare_analysis(AnalysisRequest::OperatingPoint)
        .unwrap_err();
    assert!(error.contains("has no verified pin geometry"));
    assert_eq!(editor.analysis_status().result.unwrap().id, previous.id);
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    Ok(())
}

#[test]
fn stored_spice_commands_are_refused_without_changing_results_settings_or_repeat()
-> Result<(), String> {
    use tiara_circuit::schematic_document::SpiceTextAction;
    use tiara_circuit::spice_commands::{CommandRow, PROCESSING_UNSUPPORTED};
    let mut editor = Editor::default();
    editor.example();
    run(&mut editor, AnalysisRequest::OperatingPoint)?;
    editor
        .sheet
        .edit_spice_commands(
            &[CommandRow {
                command: ".TEMP".into(),
                value: "25".into(),
            }],
            None,
            SpiceTextAction::Accept,
        )
        .map_err(|error| error.to_string())?;
    let before =
        serde_json::to_value(editor.analysis_status()).map_err(|error| error.to_string())?;
    assert_eq!(
        editor
            .prepare_analysis(AnalysisRequest::Transient {
                settings: TransientSettings {
                    end_display: "2m".into(),
                    ..TransientSettings::default()
                }
            })
            .unwrap_err(),
        PROCESSING_UNSUPPORTED
    );
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).map_err(|error| error.to_string())?,
        before
    );
    assert!(editor.netlist().contains(PROCESSING_UNSUPPORTED));
    assert!(
        editor
            .snapshot()
            .notices
            .iter()
            .any(|notice| notice == PROCESSING_UNSUPPORTED)
    );
    assert_eq!(
        editor
            .open_spice_export_named("Stored commands".into(), true)?
            .blocked
            .as_deref(),
        Some(PROCESSING_UNSUPPORTED)
    );
    assert_eq!(
        editor.prepare_symbolic_transfer().unwrap_err(),
        PROCESSING_UNSUPPORTED
    );
    Ok(())
}

#[test]
fn steady_state_convergence_is_refused_without_substituting_a_transient_run() -> Result<(), String>
{
    let mut editor = Editor::default();
    editor.example();
    let previous = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let transient = editor.analysis_settings.transient.clone();
    let settings = crate::SteadyStateDraft {
        values: ["0.25", "2", "4", "0.5"].map(str::to_owned),
        ..crate::SteadyStateDraft::default()
    };
    let refusal = editor
        .prepare_analysis(AnalysisRequest::SteadyState { settings })
        .unwrap_err();
    assert!(refusal.contains("state convergence solver"));
    assert!(!refusal.contains(".TRAN"));
    assert_eq!(editor.analysis_status().result.unwrap().id, previous.id);
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    assert_eq!(editor.analysis_settings.transient, transient);
    let repeated = editor.prepare_analysis(AnalysisRequest::Repeat)?;
    assert!(matches!(
        repeated.plan,
        Plan::Single(Analysis::OperatingPoint)
    ));
    assert!(matches!(
        editor.last_request.as_ref(),
        Some(AnalysisRequest::OperatingPoint)
    ));
    Ok(())
}

#[test]
fn steady_state_newton_and_native_requests_preserve_previous_repeat_and_results()
-> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let previous = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let mut settings = crate::SteadyStateDraft {
        values: ["0", "2", "4", "1"].map(str::to_owned),
        ..crate::SteadyStateDraft::default()
    };
    for method in [
        crate::steady_state::Method::FiniteDifferenceJacobian,
        crate::steady_state::Method::BroydenUpdateJacobian,
    ] {
        settings.method = method;
        assert!(
            editor
                .prepare_analysis(AnalysisRequest::SteadyState {
                    settings: settings.clone()
                })
                .unwrap_err()
                .contains("unavailable steady-state solver")
        );
        assert!(matches!(
            editor.last_request,
            Some(AnalysisRequest::OperatingPoint)
        ));
        assert_eq!(editor.analysis_status().result.unwrap().id, previous.id);
    }
    editor.native_file = true;
    settings.method = crate::steady_state::Method::Transient;
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::SteadyState { settings })
            .unwrap_err()
            .contains("state convergence solver")
    );
    assert!(matches!(
        editor.last_request,
        Some(AnalysisRequest::OperatingPoint)
    ));
    Ok(())
}

#[test]
fn identical_documents_cannot_accept_each_others_pending_analysis() -> Result<(), String> {
    let mut first = Editor::default();
    first.example();
    let prepared = first.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let result = prepared.execute()?;
    let mut second = Editor::default();
    second.example();
    assert!(
        first
            .sheet
            .document()
            .same_contents(second.sheet.document())
    );
    assert!(second.finish_analysis(&prepared, result).is_err());
    assert!(second.analysis_status().pages.is_empty());
    Ok(())
}

#[test]
fn selection_changes_do_not_invalidate_pending_analysis() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let prepared = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let result = prepared.execute()?;
    editor.sheet.select_all();
    editor.finish_analysis(&prepared, result)?;
    assert_eq!(editor.analysis_status().pages.len(), 1);
    Ok(())
}

#[test]
fn equal_sibling_macro_bodies_cannot_accept_each_others_analysis() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let body = editor.sheet.document().clone();
    let mut parent = tiara_circuit::schematic_document::Sheet::default();
    let first = parent.place("U", Point::new(0, 0));
    let second = parent.place("U", Point::new(20, 0));
    assert!(parent.set_macro_body(first, body.clone()));
    assert!(parent.set_macro_body(second, body));
    parent.select(first, false);
    assert!(parent.enter_macro());
    editor.sheet = parent;
    let prepared = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let result = prepared.execute()?;
    assert!(editor.sheet.leave_macro());
    editor.sheet.select(second, false);
    assert!(editor.sheet.enter_macro());
    assert!(editor.finish_analysis(&prepared, result).is_err());
    assert!(editor.analysis_status().pages.is_empty());
    Ok(())
}

#[test]
fn real_transient_solver_tables_feed_fourier_without_a_javascript_signal_model()
-> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let result = run(
        &mut editor,
        AnalysisRequest::Transient {
            settings: TransientSettings::default(),
        },
    )?;
    let output = result
        .table
        .columns
        .iter()
        .find(|name| *name == "V(2)")
        .ok_or("Missing divider output")?;
    let table = Table {
        columns: result.table.columns.clone(),
        rows: result.table.rows.clone(),
    };
    let coefficients = tiara_simulation::fourier::from_table(&table, output, 0.0, 1e-6, 128, true)?;
    assert!((coefficients.harmonics[0].real - 10.0 / 2.0).abs() < 1e-10);
    assert!(coefficients.thd_percent(10)?.is_none());
    // Transform preparation does not publish a diagram or alter the active run.
    assert_eq!(editor.analysis_status().pages.len(), 1);
    assert_eq!(
        editor
            .analysis_status()
            .result
            .ok_or("Missing transient")?
            .id,
        result.id
    );
    Ok(())
}

#[test]
fn result_print_requires_current_page_name_and_live_revision() -> Result<(), String> {
    use super::super::ResultPageAction;

    let mut editor = Editor::default();
    editor.example();
    assert!(editor.validate_result_page("absent", "", None).is_err());
    let first = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    editor.validate_result_page(&first.id, &first.title, None)?;
    let mut second = run(&mut editor, AnalysisRequest::Repeat)?;
    assert!(
        editor
            .validate_result_page(&first.id, &first.title, None)
            .is_err()
    );
    let name = "  named page  ";
    editor.change_result_page(ResultPageAction::Rename { name: name.into() })?;
    assert!(
        editor
            .validate_result_page(&second.id, &second.title, None)
            .is_err()
    );
    editor.validate_result_page(&second.id, name, None)?;
    second.sample_revision = Some("new".into());
    editor.result_pages.replace(second.clone())?;
    for stale in [None, Some("old")] {
        assert!(
            editor
                .validate_result_page(&second.id, name, stale)
                .is_err()
        );
    }
    editor.validate_result_page(&second.id, name, Some("new"))?;
    editor.change_result_page(ResultPageAction::Clear)?;
    assert!(
        editor
            .validate_result_page(&second.id, name, Some("new"))
            .is_err()
    );
    Ok(())
}

#[test]
fn result_pages_keep_actual_runs_and_apply_activation_rename_and_deletion() -> Result<(), String> {
    use super::super::ResultPageAction;
    let mut editor = Editor::default();
    editor.example();
    let first = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let second = run(&mut editor, AnalysisRequest::Repeat)?;
    let third = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(editor.analysis_status().pages.len(), 3);
    editor.change_result_page(ResultPageAction::Activate {
        id: first.id.clone(),
    })?;
    assert_eq!(
        editor
            .analysis_status()
            .result
            .ok_or("Missing active page")?
            .id,
        first.id
    );
    for name in ["  Same name  ", "", "  ", "DC operating point"] {
        let status = editor.change_result_page(ResultPageAction::Rename { name: name.into() })?;
        assert_eq!(status.pages[0].name, name);
        assert_eq!(
            status.result.ok_or("Missing renamed page")?.table.rows,
            first.table.rows
        );
    }
    assert!(
        editor
            .change_result_page(ResultPageAction::Activate {
                id: "missing".into()
            })
            .is_err()
    );
    assert!(
        editor
            .change_result_page(ResultPageAction::Delete {
                id: "missing".into()
            })
            .is_err()
    );
    assert_eq!(editor.analysis_status().pages.len(), 3);
    editor.change_result_page(ResultPageAction::Delete { id: second.id })?;
    assert_eq!(
        editor
            .analysis_status()
            .result
            .ok_or("Missing active page")?
            .id,
        first.id
    );
    editor.change_result_page(ResultPageAction::Delete { id: first.id })?;
    assert_eq!(
        editor
            .analysis_status()
            .result
            .ok_or("Missing adjacent page")?
            .id,
        third.id
    );
    let status = editor.change_result_page(ResultPageAction::Delete { id: third.id })?;
    assert!(status.result.is_none());
    assert!(status.pages.is_empty());
    assert!(status.can_repeat);
    assert!(
        editor
            .change_result_page(ResultPageAction::Rename {
                name: "empty".into()
            })
            .is_err()
    );
    run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(editor.analysis_status().pages.len(), 1);
    assert!(
        editor
            .change_result_page(ResultPageAction::Clear)?
            .pages
            .is_empty()
    );
    Ok(())
}

#[test]
fn page_rename_uses_the_active_page_at_commit_and_clear_preserves_repeat() -> Result<(), String> {
    use super::super::ResultPageAction;
    let mut editor = Editor::default();
    editor.example();
    let first = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let second = run(&mut editor, AnalysisRequest::Repeat)?;
    editor.change_result_page(ResultPageAction::Activate {
        id: first.id.clone(),
    })?;
    editor.change_result_page(ResultPageAction::Activate { id: second.id })?;
    let status = editor.change_result_page(ResultPageAction::Rename {
        name: "Current at commit".into(),
    })?;
    assert_eq!(status.pages[0].name, first.title);
    assert_eq!(status.pages[1].name, "Current at commit");
    assert!(editor.result_pages.publish(first).is_err());
    assert_eq!(editor.analysis_status().pages.len(), 2);
    assert!(
        serde_json::from_str::<ResultPageAction>(r#"{"type":"activate","id":"x","extra":true}"#)
            .is_err()
    );
    editor.change_result_page(ResultPageAction::Clear)?;
    let result = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(
        editor
            .analysis_status()
            .result
            .ok_or("Missing repeated page")?
            .id,
        result.id
    );
    editor.new_document();
    assert!(editor.analysis_status().pages.is_empty());
    Ok(())
}

#[test]
fn native_engineering_suffixes_persist_through_linear_transfer_save_and_repeat()
-> Result<(), String> {
    let mut editor = Editor::default();
    let dir = tempfile::tempdir().map_err(|why| why.to_string())?;
    let input = dir.path().join("Single.tsc");
    std::fs::write(&input, rlc_single_mode(&native_example("analog/rlc.tsc"))?)
        .map_err(|why| why.to_string())?;
    editor.open(&input)?;
    let fields = AcTransferSettings {
        start_frequency: "1m".into(),
        end_frequency: "max(1M, 10k)".into(),
        points: "3".into(),
        sweep_type: Spacing::Linear,
        ..AcTransferSettings::default()
    };
    let result = run(
        &mut editor,
        AnalysisRequest::AcTransfer { settings: fields },
    )?;
    assert_eq!(result.table.rows.len(), 3);
    for (row, hz) in result.table.rows.iter().zip([1e-3, 500_000.000_5, 1e6]) {
        assert!((row[0] / hz - 1.).abs() < 1e-12);
    }
    assert_eq!(
        run(&mut editor, AnalysisRequest::Repeat)?.table.rows,
        result.table.rows
    );
    let target = dir.path().join("Engineering.tsc");
    editor.save(&target)?;
    let mut reopened = Editor::default();
    reopened.open(&target)?;
    let saved = reopened
        .native_ac_transfer_settings()?
        .native_request()?
        .setup;
    assert_eq!(saved.start.to_bits(), 1e-3_f64.to_bits());
    assert_eq!(saved.stop.to_bits(), 1e6_f64.to_bits());
    Ok(())
}

#[test]
fn native_engineering_suffixes_reuse_the_resolved_nodal_frequency_and_retain_text()
-> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&native_example("analog/rc.tsc"))?;
    for (input, hz) in [("1m", 1e-3), ("1M", 1e6), ("1M / 5k", 200.)] {
        let result = run(
            &mut editor,
            AnalysisRequest::AcNodal {
                frequency: input.into(),
            },
        )?;
        assert!((result.table.rows[0][0] / hz - 1.).abs() < 1e-12);
        assert_eq!(
            editor.analysis_status().ac_nodal_frequency.as_deref(),
            Some(input)
        );
        assert_eq!(
            run(&mut editor, AnalysisRequest::Repeat)?.table.rows,
            result.table.rows
        );
    }
    editor.example();
    let draft = run(
        &mut editor,
        AnalysisRequest::AcNodal {
            frequency: "1M".into(),
        },
    )?;
    assert!((draft.table.rows[0][0] - 1e-3).abs() < 1e-12);
    Ok(())
}

#[test]
fn native_ac_transfer_uses_generator_input_and_matches_the_manual_rlc_response()
-> Result<(), String> {
    let mut editor = Editor::default();
    let source = native_example("analog/rlc.tsc");
    editor.open(&source)?;
    let settings = AcTransferSettings {
        start_frequency: "10k".into(),
        end_frequency: "1M".into(),
        points: "41".into(),
        diagrams: vec![AcDiagram::Amplitude, AcDiagram::Bode, AcDiagram::Nyquist],
        ..AcTransferSettings::default()
    };
    let request = AnalysisRequest::AcTransfer {
        settings: settings.clone(),
    };
    let original = editor
        .native_ac_transfer_settings()?
        .native_request()?
        .setup;
    assert_eq!(original.points, 40);

    let single = super::super::editor_tests::test_file("native-ac-transfer-single.tsc")
        .map_err(|error| error.to_string())?;
    std::fs::write(&single, rlc_single_mode(&source)?).map_err(|error| error.to_string())?;
    let opened = editor.open(&single);
    std::fs::remove_file(single).map_err(|error| error.to_string())?;
    assert!(!opened?.modified);
    assert_eq!(
        editor
            .native_ac_transfer_settings()?
            .native_request()?
            .setup,
        original
    );
    let mut failed = editor.prepare_analysis(request.clone())?;
    failed.netlist.lines.clear();
    assert!(
        failed
            .execute_with_fallback(|_, reason| Err(reason.into()))
            .is_err()
    );
    let prepared = editor.prepare_analysis(request)?;
    assert!(!editor.analysis_status().can_repeat);
    assert_eq!(
        editor
            .native_ac_transfer_settings()?
            .native_request()?
            .setup,
        original
    );
    assert!(!editor.snapshot().modified);
    let result = prepared.execute_with_fallback(|_, reason| Err(reason.into()))?;
    let result = editor.finish_analysis(&prepared, result)?;
    check_manual_rlc_response(&result)?;
    let Some(NativeSetupStatus::Ready { settings: accepted }) =
        editor.analysis_status().native_ac_transfer
    else {
        return Err("The accepted native setup should be available".into());
    };
    let accepted_setup = settings.native_request()?.setup;
    assert_eq!(accepted.native_request()?.setup, accepted_setup);
    assert_eq!(accepted.diagrams, settings.diagrams);
    assert!(editor.analysis_status().can_repeat);
    assert!(editor.snapshot().modified);
    let repeated = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_ne!(repeated.id, result.id);
    assert_eq!(repeated.table.rows, result.table.rows);
    assert!(!editor.edit(crate::Edit::Undo {})?.modified);
    assert_eq!(
        editor.native_ac_transfer_settings()?.diagrams,
        AcTransferSettings::default().diagrams
    );
    assert_eq!(
        editor
            .native_ac_transfer_settings()?
            .native_request()?
            .setup,
        original
    );
    assert!(editor.edit(crate::Edit::Redo {})?.modified);

    let target = super::super::editor_tests::test_file("native-ac-transfer-saved.tsc")
        .map_err(|error| error.to_string())?;
    assert!(!editor.save(&target)?.modified);
    let mut reopened = Editor::default();
    reopened.open(&target)?;
    std::fs::remove_file(target).map_err(|error| error.to_string())?;
    let restored = reopened.native_ac_transfer_settings()?;
    assert_eq!(restored.native_request()?.setup, accepted_setup);
    assert_eq!(restored.diagrams, settings.diagrams);
    Ok(())
}

#[test]
fn saved_parameter_steps_keep_output_identity_across_indexed_ac_cases() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&native_example("analog/rlc.tsc"))?;
    let settings = editor.native_ac_transfer_settings()?;
    let mut prepared = editor.prepare_analysis(AnalysisRequest::AcTransfer { settings })?;
    let original = prepared.execute()?;
    assert!(original.curve_groups.is_empty());
    assert_eq!(original.output_groups, [vec![0, 1, 2]]);
    for (name, groups) in [
        ("Out:1", vec![vec![0], vec![1], vec![2]]),
        ("Out::1", vec![vec![0, 1, 2]]),
    ] {
        prepared.native_transfer.as_mut().unwrap().outputs[0].name = name.into();
        let run = prepared.execute()?;
        assert_eq!(run.table.rows, original.table.rows);
        assert_eq!(run.curve_groups, groups);
        assert_eq!(run.output_groups, original.output_groups);
        assert!(run.table.columns[1].starts_with(&format!("H({name} · Case ")));
        assert_eq!(
            serde_json::to_value(&run).unwrap()["curveGroups"],
            serde_json::json!(groups)
        );
    }
    Ok(())
}

#[test]
fn saved_parameter_steps_plot_original_rlc_cases_and_repeat() -> Result<(), String> {
    for path in ["analog/rlc.tsc", "analog/rlc-compressed.tsc"] {
        check_saved_rlc_case_repeat(path)?;
    }
    Ok(())
}

fn check_saved_rlc_case_repeat(path: &str) -> Result<(), String> {
    let mut editor = Editor::default();
    let source = native_example(path);
    let original = std::fs::read(&source).map_err(|why| why.to_string())?;
    editor.open(&source)?;
    let settings = editor.native_ac_transfer_settings()?;
    let prepared = editor.prepare_analysis(AnalysisRequest::AcTransfer { settings })?;
    let pages = prepared.execute_pages()?;
    assert_eq!(pages.len(), 1);
    let run = &pages[0];
    assert_eq!(run.table.columns.len(), 7);
    for (index, ohms) in [100.0, 600.0, 1100.0].into_iter().enumerate() {
        let column = 2 * index + 1;
        assert!(run.table.columns[column].starts_with("H(Out · Case "));
        assert!(run.table.columns[column].contains("R = "));
        assert_rlc_columns(run, column, ohms, 1e-9);
    }
    assert!(
        run.plots
            .as_ref()
            .is_some_and(|plots| plots.iter().all(|plot| plot.curves.len() == 3))
    );
    let accepted = editor
        .finish_analysis_pages(&prepared, pages)?
        .ok_or("Missing stepped result")?;
    assert!(!editor.snapshot().modified);
    assert!(editor.analysis_status().can_repeat);
    let repeat = editor
        .prepare_analysis(AnalysisRequest::Repeat)?
        .execute_pages()?;
    assert_eq!(repeat.len(), 1);
    assert_eq!(repeat[0].table.columns, accepted.table.columns);
    assert_eq!(repeat[0].table.rows, accepted.table.rows);

    let path = super::super::editor_tests::test_file("saved-parameter-step-rlc.tsc")
        .map_err(|why| why.to_string())?;
    editor.save(&path)?;
    let saved = std::fs::read(&path).map_err(|why| why.to_string());
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    assert_eq!(saved?, original);
    Ok(())
}

#[test]
fn saved_parameter_steps_present_parallel_cases_in_separate_pages() -> Result<(), String> {
    check_saved_parallel_cases("analog/separate.tsc", true)?;
    check_saved_parallel_cases("analog/parallel.tsc", false)
}

fn check_saved_parallel_cases(path: &str, separate: bool) -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&native_example(path))?;
    let settings = editor.native_ac_transfer_settings()?;
    let prepared = editor.prepare_analysis(AnalysisRequest::AcTransfer { settings })?;
    let pages = prepared.execute_pages()?;
    let page_count = if separate { 3 } else { 1 };
    assert_eq!(pages.len(), page_count);
    for (index, (ohms, farads)) in [(100.0, 500e-12), (200.0, 1.25e-9), (300.0, 2e-9)]
        .into_iter()
        .enumerate()
    {
        let (page, column) = if separate {
            (&pages[index], 1)
        } else {
            (&pages[0], index * 2 + 1)
        };
        assert!(page.table.columns[column].starts_with("H(Out"));
        assert_rlc_columns(page, column, ohms, farads);
    }
    editor.finish_analysis_pages(&prepared, pages)?;
    assert_eq!(editor.analysis_status().pages.len(), page_count);
    assert!(!editor.snapshot().modified);
    Ok(())
}

#[test]
fn saved_parameter_steps_combine_cartesian_cases_with_saved_list_values() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&native_example("analog/combined.tsc"))?;
    let settings = editor.native_ac_transfer_settings()?;
    let prepared = editor.prepare_analysis(AnalysisRequest::AcTransfer { settings })?;
    let pages = prepared.execute_pages()?;
    assert_eq!(pages.len(), 1);
    let run = &pages[0];
    assert_eq!(run.table.columns.len(), 13);
    let cases = [100e-12, 1e-9].into_iter().flat_map(|farads| {
        [100.0, 600.0, 1100.0]
            .into_iter()
            .map(move |ohms| (ohms, farads))
    });
    for (index, (ohms, farads)) in cases.enumerate() {
        assert_rlc_columns(run, index * 2 + 1, ohms, farads);
    }
    assert!(!editor.snapshot().modified);
    Ok(())
}

fn assert_rlc_columns(run: &AnalysisRun, magnitude: usize, resistance: f64, capacitance: f64) {
    assert_eq!(run.engine, "Built-in solver");
    assert!(!run.table.rows.is_empty());
    for row in &run.table.rows {
        let omega = std::f64::consts::TAU * row[0];
        let real = (omega.powi(2) * 1e-3).mul_add(-capacitance, 1.0);
        let imaginary = omega * resistance * capacitance;
        let gain = real.hypot(imaginary).recip();
        assert!((row[magnitude] - gain).abs() < 1e-10, "{row:?}");
        assert!(
            (row[magnitude + 1] + imaginary.atan2(real).to_degrees()).abs() < 1e-9,
            "{row:?}"
        );
    }
}

fn check_manual_rlc_response(result: &AnalysisRun) -> Result<(), String> {
    assert_eq!(result.engine, "Built-in solver");
    assert_eq!(result.table.columns, ["frequency", "H(Out)", "P(Out)"]);
    assert_eq!(result.table.rows.len(), 41);
    assert_eq!(result.table.rows[0][0].to_bits(), 10_000.0_f64.to_bits());
    assert!((result.table.rows[20][0] / 100_000.0 - 1.0).abs() < 1e-12);
    assert_eq!(
        result.table.rows[40][0].to_bits(),
        1_000_000.0_f64.to_bits()
    );
    for row in &result.table.rows {
        let omega = std::f64::consts::TAU * row[0];
        // Capacitor output from the manual's R=100 ohm, L=1 mH, C=1 nF circuit.
        let real = (omega.powi(2) * 1e-3).mul_add(-1e-9, 1.0);
        let imaginary = omega * 100.0 * 1e-9;
        assert!(
            (row[1] - real.hypot(imaginary).recip()).abs() < 1e-10,
            "{row:?}"
        );
        assert!(
            (row[2] + imaginary.atan2(real).to_degrees()).abs() < 1e-9,
            "{row:?}"
        );
    }
    let plots = result.plots.as_ref().ok_or("Missing AC transfer plots")?;
    assert_eq!(
        plots
            .iter()
            .map(|plot| plot.y_label.as_str())
            .collect::<Vec<_>>(),
        ["Gain", "Gain [dB]", "Phase [deg]", "Imaginary"]
    );
    Ok(())
}

fn native_test_payload(path: &std::path::Path) -> Result<(Vec<u8>, Vec<u8>), String> {
    use std::io::Read as _;

    let mut bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    let version_size = u32::from_le_bytes(
        bytes[15..19]
            .try_into()
            .map_err(|_| "Missing version size")?,
    );
    let payload_at = 19 + version_size as usize;
    let mut inner = bytes[..11].to_vec();
    // Store the test copy uncompressed so individual records can be adjusted.
    if bytes[payload_at - 4] & 1 == 0 {
        inner.extend_from_slice(&bytes[payload_at..]);
    } else {
        flate2::read::ZlibDecoder::new(&bytes[payload_at..])
            .read_to_end(&mut inner)
            .map_err(|error| error.to_string())?;
        bytes[payload_at - 4] &= !1;
    }
    bytes.truncate(payload_at);
    Ok((bytes, inner))
}

fn rlc_single_mode(path: &std::path::Path) -> Result<Vec<u8>, String> {
    use std::io::Cursor;
    use tiara_circuit::obss::Container;

    let (mut bytes, mut inner) = native_test_payload(path)?;
    let record = Container::open(Cursor::new(&inner))
        .and_then(|mut container| container.find(0xf280))
        .map_err(|error| error.to_string())?
        .ok_or("Missing RLC analysis mode")?;
    let at = usize::try_from(record.data_at).map_err(|error| error.to_string())?;
    assert_eq!(inner[at], 2);
    inner[at] = 0;
    bytes.extend_from_slice(&inner[11..]);
    Ok(bytes)
}

fn rc_with_generator_expressions(
    mode: u8,
    cached: &[f64],
    expressions: &[&str],
) -> Result<Vec<u8>, String> {
    use std::io::Cursor;
    use tiara_circuit::obss::Container;

    let (mut bytes, mut inner) = native_test_payload(&native_example("analog/filter.tsc"))?;
    let record = Container::open(Cursor::new(&inner))
        .and_then(|mut container| container.find(0x0211))
        .map_err(|error| error.to_string())?
        .ok_or("Missing RC generator")?;
    let start = usize::try_from(record.data_at).map_err(|error| error.to_string())?;
    let length = record.size as usize;
    // Identify the fixture's sine mode and three cached fields inside its record.
    let mut original = vec![4];
    original.extend(
        [1.0_f64, 200.0, -90.0]
            .into_iter()
            .flat_map(f64::to_le_bytes),
    );
    let at = start
        + inner[start..start + length]
            .windows(original.len())
            .position(|window| window == original)
            .ok_or("Missing the RC generator's known sine envelope")?;
    let mut end = at + original.len();
    for _ in 0..3 {
        let count = u16::from_le_bytes([inner[end], inner[end + 1]]);
        end += 2 + usize::from(count);
    }
    let mut envelope = vec![mode];
    envelope.extend(cached.iter().copied().flat_map(f64::to_le_bytes));
    for expression in expressions {
        let count = u16::try_from(expression.len() + 1).map_err(|error| error.to_string())?;
        envelope.extend(count.to_le_bytes());
        envelope.extend(expression.as_bytes());
        envelope.push(0);
    }
    let updated =
        u32::try_from(length - (end - at) + envelope.len()).map_err(|error| error.to_string())?;
    inner[start - 4..start].copy_from_slice(&updated.to_le_bytes());
    inner.splice(at..end, envelope);
    bytes.extend_from_slice(&inner[11..]);
    Ok(bytes)
}

#[test]
fn native_ac_nodal_uses_a_single_frequency_and_keeps_dc_and_repeat_separate() -> Result<(), String>
{
    let mut editor = Editor::default();
    editor.open(&native_example("analog/rc.tsc"))?;
    assert_eq!(
        editor.analysis_status().ac_nodal_frequency.as_deref(),
        Some("50")
    );
    let document = editor.sheet.document();
    let node =
        spice_netlist::node_at(document, Point::new(31, 20)).ok_or("Missing RC output node")?;
    let passive = |label| -> Result<f64, String> {
        let part = document
            .parts()
            .iter()
            .find(|part| part.label == label)
            .ok_or("Missing RC passive")?;
        part.value
            .parse()
            .map_err(|why: std::num::ParseFloatError| why.to_string())
    };
    let omega_tau = std::f64::consts::TAU * 200.0 * passive("R1")? * passive("C1")?;
    let ac = run(
        &mut editor,
        AnalysisRequest::AcNodal {
            frequency: "200".into(),
        },
    )?;
    assert_eq!(ac.title, "AC Nodal Voltages");
    assert_eq!(ac.engine, "Built-in solver");
    assert!(ac.plots.as_ref().is_some_and(Vec::is_empty));
    assert!(ac.summary.contains("200 Hz") && ac.summary.contains("V RMS"));
    let [row] = ac.table.rows.as_slice() else {
        return Err("Expected one AC test frequency".into());
    };
    let column = |name| {
        ac.table
            .columns
            .iter()
            .position(|column| column == &name)
            .ok_or("Missing AC column")
    };
    assert!((row[0] - 200.0).abs() < 1e-12);
    let rms = 2.0_f64.sqrt().recip() / 1.0_f64.hypot(omega_tau);
    assert!((row[column(format!("V({node})"))?] - rms).abs() < 1e-8);
    assert!((row[column(format!("P({node})"))?] + omega_tau.atan().to_degrees()).abs() < 1e-7);

    let invalid = editor
        .prepare_analysis(AnalysisRequest::AcNodal {
            frequency: "0".into(),
        })
        .unwrap_err();
    assert!(invalid.contains("Frequency must be greater than zero"));
    assert_eq!(editor.analysis_status().result.unwrap().id, ac.id);
    let repeated = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(repeated.table.rows, ac.table.rows);
    assert_ne!(repeated.id, ac.id);
    assert_eq!(
        editor.analysis_status().ac_nodal_frequency.as_deref(),
        Some("200")
    );
    assert!(!editor.sheet.document().is_modified());

    let dc = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    assert_eq!(dc.domain, "point");
    assert!(dc.table.columns.contains(&format!("V({node})")));
    assert!(!dc.table.columns.iter().any(|name| name.starts_with("P(")));
    assert_eq!(
        run(&mut editor, AnalysisRequest::Repeat)?.table.rows,
        dc.table.rows
    );
    assert_eq!(
        editor.analysis_status().ac_nodal_frequency.as_deref(),
        Some("200")
    );
    Ok(())
}

#[test]
fn native_ac_nodal_probe_reports_output_phase_relative_to_the_generator() -> Result<(), String> {
    use super::super::{NodalProbeTarget, NodalVoltageReading};

    let mut editor = Editor::default();
    editor.open(&native_example("analog/filter.tsc"))?;
    let (output, omega_tau) = rc_output(&editor, 200.0)?;
    let mut previous_angle: Option<f64> = None;
    for basis in [AcBaseFunction::Cosine, AcBaseFunction::Sine] {
        let prepared = editor
            .prepare_analysis(AnalysisRequest::AcNodal {
                frequency: "200".into(),
            })?
            .with_ac_base_function(basis);
        let result = editor.finish_analysis(&prepared, prepared.execute()?)?;
        let reading = editor.probe_nodal_voltage(&NodalProbeTarget {
            result_id: result.id,
            at: output,
            wire: None,
            part: None,
        })?;
        let Some(NodalVoltageReading::Ac { reading, .. }) = reading else {
            return Err("Missing generator-referenced AC voltage".into());
        };
        assert!((reading.peak - 1.0_f64.hypot(omega_tau).recip()).abs() < 1e-8);
        let relative = reading
            .relative_phase
            .ok_or("Missing generator-relative phase")?;
        assert!((relative + omega_tau.atan().to_degrees()).abs() < 1e-7);
        let phase = reading.phase.ok_or("Missing AC phase")?;
        if let Some(previous) = previous_angle {
            assert!(((phase - previous).rem_euclid(360.0) - 90.0).abs() < 1e-7);
        }
        previous_angle = Some(phase);
    }
    Ok(())
}

fn rc_output(editor: &Editor, frequency: f64) -> Result<(Point, f64), String> {
    let document = editor.sheet.document();
    let capacitor = document
        .parts()
        .iter()
        .find(|part| part.kind == "C")
        .ok_or("Missing capacitor")?;
    let resistor = document
        .parts()
        .iter()
        .find(|part| part.kind == "R")
        .ok_or("Missing resistor")?;
    let output = capacitor
        .joins()
        .into_iter()
        .find(|point| spice_netlist::node_at(document, *point).is_some_and(|node| node != "0"))
        .ok_or("Missing RC output terminal")?;
    let omega_tau =
        std::f64::consts::TAU * frequency * value(&resistor.value)? * value(&capacitor.value)?;
    Ok((output, omega_tau))
}

#[test]
fn ac_nodal_frequency_rejects_mismatched_results_before_accepting_setup() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let dc = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let mut prepared = editor.prepare_analysis(AnalysisRequest::AcNodal {
        frequency: "1k".into(),
    })?;
    prepared.netlist.lines.push("XUnknown 1 0 Unknown".into());
    let error = prepared
        .execute_with_fallback(|_, _| {
            Ok(Table {
                columns: vec!["frequency".into(), "V(1)".into(), "P(1)".into()],
                rows: vec![vec![100.0, 1.0, 0.0]],
            })
        })
        .unwrap_err();
    assert!(error.contains("different frequency"));
    assert_eq!(editor.analysis_status().result.unwrap().id, dc.id);
    assert!(editor.analysis_status().ac_nodal_frequency.is_none());
    assert_eq!(run(&mut editor, AnalysisRequest::Repeat)?.title, dc.title);
    let external = prepared.execute_with_fallback(|_, _| {
        Ok(Table {
            columns: [
                "frequency",
                "Re(V(out))",
                "Im(V(out))",
                "Re(I(V1))",
                "Im(I(V1))",
            ]
            .map(str::to_owned)
            .to_vec(),
            rows: vec![vec![1000.0, 3.0, -4.0, 0.003, 0.004]],
        })
    })?;
    assert_eq!(external.engine, "External simulator");
    assert_eq!(external.table.columns, ["frequency", "V(out)", "P(out)"]);
    assert_eq!(external.nodal.currents.get("V1"), Some(&(0.003, 0.004)));
    assert!((external.table.rows[0][1] - 5.0).abs() < 1e-12);
    assert!((external.table.rows[0][2] - (-4.0_f64).atan2(3.0).to_degrees()).abs() < 1e-12);
    let run = run(
        &mut editor,
        AnalysisRequest::AcNodal {
            frequency: "1k".into(),
        },
    )?;
    assert!((run.table.rows[0][0] - 1000.0).abs() < 1e-12);
    assert_eq!(
        editor.analysis_status().ac_nodal_frequency.as_deref(),
        Some("1k")
    );
    Ok(())
}

#[test]
fn ac_phasor_power_uses_the_measured_complex_rms_product() -> Result<(), String> {
    let mut editor = meter_editor();
    editor.open(&native_example("meters/ac-power.tsc"))?;
    let result = run(&mut editor, AnalysisRequest::AcPhasor)?;
    let diagram = result
        .phasor_diagram
        .ok_or("Missing power phasor diagram")?;
    let vector = diagram
        .vectors
        .iter()
        .find(|vector| vector.unit == "VA")
        .ok_or("Missing apparent power vector")?;
    let inductive_reactance = std::f64::consts::TAU * diagram.frequency;
    let impedance = 1000.0_f64.hypot(inductive_reactance);
    let squared_current = 0.5 / impedance.powi(2);
    // The sample's sense terminals are across the inductor.
    assert!(vector.real.abs() < 1e-10);
    assert!(
        squared_current
            .mul_add(-inductive_reactance, vector.imaginary)
            .abs()
            < 1e-10,
        "{diagram:?}"
    );
    Ok(())
}

#[test]
fn ac_phasor_rc_example_reconstructs_the_voltage_triangle_in_both_bases() -> Result<(), String> {
    let mut editor = meter_editor();
    let snapshot = editor.open(&native_example("meters/phasors.tsc"))?;
    let part_value = |kind| {
        snapshot
            .parts
            .iter()
            .find(|part| part.kind == kind)
            .ok_or_else(|| format!("Missing {kind}"))
            .and_then(|part| value(&part.value))
    };
    let resistance = part_value("R")?;
    let capacitance = part_value("C")?;
    let calculate = |editor: &mut Editor, request, basis| {
        let prepared = editor
            .prepare_analysis(request)?
            .with_ac_base_function(basis);
        let result = prepared.execute()?;
        editor
            .finish_analysis(&prepared, result)?
            .phasor_diagram
            .ok_or_else(|| "Missing phasor diagram".to_owned())
    };
    let cosine = calculate(
        &mut editor,
        AnalysisRequest::AcPhasor,
        AcBaseFunction::Cosine,
    )?;
    let sine = calculate(&mut editor, AnalysisRequest::Repeat, AcBaseFunction::Sine)?;
    assert_eq!(cosine.vectors.len(), 3);
    assert!(cosine.frequency > 0.0);
    assert!((sine.frequency - cosine.frequency).abs() < 1e-10);
    let find = |name| {
        cosine
            .vectors
            .iter()
            .find(|vector| vector.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("Missing {name}: {:?}", cosine.vectors))
    };
    let (source, resistor, capacitor) = (find("Vinm")?, find("VR")?, find("VC")?);
    let omega_rc = std::f64::consts::TAU * cosine.frequency * resistance * capacitance;
    let expected_capacitor = 5.0 / 1.0_f64.hypot(omega_rc);
    assert!((source.amplitude - 5.0).abs() < 1e-9);
    assert!(
        (capacitor.amplitude - expected_capacitor).abs() < 1e-9,
        "{cosine:?}"
    );
    assert!(
        expected_capacitor
            .mul_add(-omega_rc, resistor.amplitude)
            .abs()
            < 1e-9
    );
    assert!((resistor.real + capacitor.real - source.real).abs() < 1e-9);
    assert!((resistor.imaginary + capacitor.imaginary - source.imaginary).abs() < 1e-9);
    for (before, after) in cosine.vectors.iter().zip(sine.vectors) {
        assert_eq!(before.name, after.name);
        assert_eq!(before.unit, "V");
        assert!((after.real + before.imaginary).abs() < 1e-9);
        assert!((after.imaginary - before.real).abs() < 1e-9);
    }
    assert!(editor.analysis_status().can_repeat);
    assert!(editor.nodal_probe_page().is_none());
    Ok(())
}

#[test]
fn ac_phasor_rejects_named_bad_generators_and_never_publishes_a_stale_run() -> Result<(), String> {
    use tiara_circuit::schematic_document::NoteKind;

    let mut editor = Editor::default();
    let snapshot = editor.example();
    let source = snapshot
        .parts
        .iter()
        .find(|part| part.kind == "V")
        .ok_or("Missing source")?;
    let [positive, negative] = source
        .joins()
        .try_into()
        .map_err(|_| "Missing source terminals")?;
    editor
        .sheet
        .place_analysis_marker(NoteKind::Output, positive, negative)
        .ok_or("Missing output")?;
    editor.sheet.set_value(source.id, "SIN(0 3 1k 0 0 90)");
    let accepted = run(&mut editor, AnalysisRequest::AcPhasor)?;
    let diagram = accepted
        .phasor_diagram
        .as_ref()
        .ok_or("Missing draft phasor diagram")?;
    assert!((diagram.frequency - 1000.0).abs() < 1e-9);
    assert!((diagram.vectors[0].real - 3.0).abs() < 1e-9);
    assert!(diagram.vectors[0].imaginary.abs() < 1e-9);
    let prepared = editor.prepare_analysis(AnalysisRequest::Repeat)?;
    let unpublished = prepared.execute()?;
    editor.sheet.set_value(source.id, "PWL(0 0 1m 1)");
    let failure = editor
        .prepare_analysis(AnalysisRequest::Repeat)
        .unwrap_err();
    assert!(failure.contains(&source.label) && failure.contains("not sinusoidal"));
    let stale = editor.finish_analysis(&prepared, unpublished).unwrap_err();
    assert!(stale.contains("circuit changed"));
    assert_eq!(
        editor
            .analysis_status()
            .result
            .ok_or("Missing previous result")?
            .id,
        accepted.id
    );
    assert!(editor.analysis_status().can_repeat);
    Ok(())
}

#[test]
fn ac_rc_response_and_every_diagram_follow_independent_circuit_equations() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    editor.sheet.place_pinned_with_value(
        "C",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 6)),
        ],
        "1u",
    );
    let settings = AcTransferSettings {
        start_frequency: "10".into(),
        end_frequency: "1k".into(),
        points: "101".into(),
        sweep_type: Spacing::Linear,
        diagrams: vec![
            AcDiagram::Amplitude,
            AcDiagram::Phase,
            AcDiagram::Bode,
            AcDiagram::Nyquist,
            AcDiagram::GroupDelay,
        ],
        ..AcTransferSettings::default()
    };
    let result = run(&mut editor, AnalysisRequest::AcTransfer { settings })?;
    assert_eq!(result.domain, "frequency");
    let output = result
        .table
        .columns
        .iter()
        .position(|name| name == "V(2)")
        .ok_or("Missing output")?;
    let tau = 500.0 * 1e-6;
    for row in &result.table.rows {
        let omega_tau = std::f64::consts::TAU * row[0] * tau;
        let magnitude = 5.0 / omega_tau.mul_add(omega_tau, 1.0).sqrt();
        assert!((row[output] - magnitude).abs() < 1e-10);
    }
    let diagrams = result.plots.as_ref().ok_or("Missing AC diagrams")?;
    assert_eq!(diagrams.len(), 5);
    for diagram in diagrams {
        let curve = diagram
            .curves
            .iter()
            .find(|curve| curve.name == "V(2)")
            .ok_or("Missing diagram output")?;
        for (index, point) in curve.points.iter().enumerate() {
            let row = &result.table.rows[index];
            let omega_tau = std::f64::consts::TAU * row[0] * tau;
            let real = 5.0 / omega_tau.mul_add(omega_tau, 1.0);
            let imaginary = -real * omega_tau;
            let expected = match diagram.title {
                "Amplitude" => real.hypot(imaginary),
                "Phase" => imaginary.atan2(real).to_degrees(),
                "Bode amplitude" => 20.0 * real.hypot(imaginary).log10(),
                "Nyquist" => imaginary,
                "Group Delay" => {
                    // Independently differentiate the analytic phase across adjacent samples.
                    let left = index.saturating_sub(1);
                    let right = (index + 1).min(result.table.rows.len() - 1);
                    let at = |index: usize| {
                        -(std::f64::consts::TAU * result.table.rows[index][0] * tau).atan()
                    };
                    -(at(right) - at(left))
                        / (std::f64::consts::TAU
                            * (result.table.rows[right][0] - result.table.rows[left][0]))
                }
                _ => return Err("Unknown AC plot".into()),
            };
            let point = point.ok_or("Undefined RC point")?;
            assert!((point[1] - expected).abs() < 1e-10, "{}", diagram.title);
            if diagram.title == "Nyquist" {
                assert!((point[0] - real).abs() < 1e-10);
            }
        }
    }
    let repeated = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_ne!(result.id, repeated.id);
    assert_eq!(editor.analysis_status().result.unwrap().id, repeated.id);
    assert_eq!(result.table.rows, repeated.table.rows);
    assert_eq!(
        serde_json::to_value(result.plots).unwrap(),
        serde_json::to_value(repeated.plots).unwrap()
    );
    let logarithmic = run(
        &mut editor,
        AnalysisRequest::AcTransfer {
            settings: AcTransferSettings {
                diagrams: Vec::new(),
                ..AcTransferSettings::default()
            },
        },
    )?;
    assert_eq!(logarithmic.table.rows.len(), 100);
    assert!((logarithmic.table.rows.last().unwrap()[0] - 1e6).abs() < 1e-6);
    assert!(logarithmic.plots.unwrap().is_empty());
    Ok(())
}

#[test]
fn linear_ac_external_fallback_keeps_its_directive_and_refuses_unrecognized_phase_columns()
-> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let previous = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let mut prepared = editor.prepare_analysis(AnalysisRequest::AcTransfer {
        settings: AcTransferSettings {
            sweep_type: Spacing::Linear,
            ..AcTransferSettings::default()
        },
    })?;
    prepared
        .netlist
        .lines
        .push("X1 1 0 OWNED_SUBCIRCUIT".into());
    let result = prepared.execute_with_fallback(|netlist, _| {
        assert_eq!(
            netlist.asking.as_ref().unwrap().directive(),
            ".AC LIN 100 10 1meg"
        );
        Ok(Table {
            columns: vec!["frequency".into(), "real(out)".into()],
            rows: vec![vec![10.0, 1.0]],
        })
    });
    assert!(result.unwrap_err().contains("phase degrees"));
    assert_eq!(
        editor.analysis_status().result.unwrap().table.rows,
        previous.table.rows
    );
    let valid = prepared.execute_with_fallback(|_, _| {
        Ok(Table {
            columns: vec!["frequency".into(), "V(out)".into(), "P(out)".into()],
            rows: vec![vec![10.0, 1.0, -45.0]],
        })
    })?;
    assert_eq!(valid.engine, "External simulator");
    assert_eq!(valid.plots.unwrap().len(), 2);
    Ok(())
}

fn marker_sweep() -> AnalysisRequest {
    AnalysisRequest::DcTransfer {
        settings: DcTransferSettings {
            main: SweepSettings {
                input: "V1".into(),
                start: "0".into(),
                end: "4".into(),
                points: "3".into(),
                sweep_type: Spacing::Linear,
            },
            ..DcTransferSettings::default()
        },
    }
}

#[test]
fn dc_post_processor_replays_native_functions_and_preserves_surviving_columns() -> Result<(), String>
{
    use tiara_circuit::schematic_document::{NoteKind, SavedCurve};
    let mut editor = Editor::default();
    editor.example();
    let marker = editor
        .sheet
        .place_analysis_marker(NoteKind::Output, Point::new(44, 20), Point::new(44, 36))
        .ok_or("Missing output")?;
    editor.sheet.set_marker_label(marker, "VM1".into())?;
    let function = |name: &str, expression: &str| SavedCurve {
        name: name.into(),
        expression: expression.into(),
        x_expression: None,
        inputs: Vec::new(),
    };
    editor.sheet.set_saved_curves(
        "sweep",
        vec![
            function("Quarter", "VM1(x)/2"),
            function("Invalid", "unknown(x)"),
            function("Delta", "x - Quarter(x)"),
        ],
    )?;
    for request in [marker_sweep(), AnalysisRequest::Repeat] {
        let run = run(&mut editor, request)?;
        assert_eq!(run.table.columns, ["V1", "VM1", "Quarter", "Delta"]);
        assert_eq!(run.processing.errors.len(), 1);
        assert!(run.processing.errors[0].contains("Invalid"));
        for row in &run.table.rows {
            assert!((row[2] - row[0] / 4.0).abs() < 1e-10);
            assert!(row[0].mul_add(-0.75, row[3]).abs() < 1e-10);
        }
    }
    editor.sheet.set_marker_label(marker, "NewTap".into())?;
    let run = run(&mut editor, marker_sweep())?;
    assert_eq!(run.table.columns, ["V1", "NewTap"]);
    assert_eq!(run.processing.errors.len(), 3);
    Ok(())
}

#[test]
fn dc_marker_sweep_preserves_terminal_order_and_external_column_identity() -> Result<(), String> {
    use tiara_circuit::schematic_document::NoteKind;
    let mut editor = Editor::default();
    editor.example();
    let source = Point::new(12, 20);
    let middle = Point::new(44, 20);
    let ground = Point::new(44, 36);
    for (name, signal, reference) in [
        ("Tap:2", middle, ground),
        ("Drop:1", source, middle),
        ("Reverse", middle, source),
        ("Inverted", ground, source),
    ] {
        let id = editor
            .sheet
            .place_analysis_marker(NoteKind::Output, signal, reference)
            .unwrap();
        editor.sheet.set_marker_label(id, name.into())?;
    }
    let mut prepared = editor.prepare_analysis(marker_sweep())?;
    let result = prepared.execute()?;
    assert_eq!(result.curve_groups, [vec![1], vec![0], vec![3], vec![2]]);
    assert_eq!(
        result.table.columns,
        ["V1", "Tap:2", "Drop:1", "Reverse", "Inverted"]
    );
    for row in &result.table.rows {
        let tap = row[0] * 1000.0 / (1000.0 + 1000.0);
        for (actual, expected) in row[1..]
            .iter()
            .zip([tap, row[0] - tap, tap - row[0], -row[0]])
        {
            assert!((actual - expected).abs() < 1e-10);
        }
    }
    assert_eq!(
        run(&mut editor, AnalysisRequest::Repeat)?.table.rows,
        result.table.rows
    );
    prepared
        .netlist
        .lines
        .push("X1 1 0 OWNED_SUBCIRCUIT".into());
    let external = prepared.execute_with_fallback(|_, _| {
        Ok(Table {
            columns: vec!["V1".into(), "v(2)".into(), "V(1)".into()],
            rows: vec![
                vec![0.0, 0.0, 0.0],
                vec![2.0, 0.25, 2.0],
                vec![4.0, 0.5, 4.0],
            ],
        })
    })?;
    assert_eq!(external.engine, "External simulator");
    assert_eq!(external.table.columns, result.table.columns);
    assert_eq!(external.table.rows[1], [2.0, 0.25, 1.75, -1.75, -2.0]);
    let missing = prepared
        .execute_with_fallback(|_, _| {
            Ok(Table {
                columns: vec!["V1".into(), "V(1)".into()],
                rows: vec![vec![0.0, 0.0]],
            })
        })
        .unwrap_err();
    assert!(
        missing.contains("Tap:2") && missing.contains("V(2)"),
        "{missing}"
    );
    let id = editor
        .sheet
        .place_analysis_marker(NoteKind::Output, source, Point::new(100, 100))
        .unwrap();
    editor.sheet.set_marker_label(id, "Floating".into())?;
    let error = editor.prepare_analysis(marker_sweep()).unwrap_err();
    assert!(error.contains("Floating reference terminal"), "{error}");
    Ok(())
}

#[test]
fn native_dc_sweep_uses_the_compiled_source_identity_without_modifying_the_file()
-> Result<(), String> {
    let mut editor = Editor::default();
    editor.open(&native_example("analog/divider.tsc"))?;
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let sources = editor.analysis_status().sources;
    assert_eq!(sources.len(), 3);
    assert!(sources[0].starts_with('V'));
    assert!(sources[1..].iter().all(|source| source.starts_with('R')));
    let AnalysisRequest::DcTransfer { mut settings } = marker_sweep() else {
        unreachable!()
    };
    settings.main.input.clone_from(&sources[0]);
    let node = spice_netlist::node_at(editor.sheet.document(), Point::new(22, 12)).unwrap();
    let result = run(&mut editor, AnalysisRequest::DcTransfer { settings })?;
    let label = format!("V({node})");
    let voltage = result
        .table
        .columns
        .iter()
        .position(|key| key == &label)
        .unwrap();
    assert_eq!(result.table.columns[0], sources[0]);
    assert_eq!(result.table.rows.len(), 3);
    for (row, input) in result.table.rows.iter().zip([0.0, 2.0, 4.0]) {
        assert!((row[voltage] - input * 8.0 / (2.0 + 8.0)).abs() < 1e-10);
    }
    assert_eq!(
        run(&mut editor, AnalysisRequest::Repeat)?.table.rows,
        result.table.rows
    );
    let AnalysisRequest::DcTransfer { mut settings } = marker_sweep() else {
        unreachable!()
    };
    settings.main.input.clone_from(&sources[1]);
    settings.main.start = "2".into();
    let sweep = run(&mut editor, AnalysisRequest::DcTransfer { settings })?;
    assert_eq!(sweep.table.columns[0], sources[1]);
    assert_eq!(sweep.table.rows.len(), 3);
    for (row, upper) in sweep.table.rows.iter().zip([2.0, 3.0, 4.0]) {
        assert!((row[voltage] - 10.0 * 8.0 / (upper + 8.0)).abs() < 1e-10);
    }
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    editor.symbols = tiara_circuit::symbol_library::SymbolLibrary::at(None);
    editor.open(&native_example("analog/current.tsc"))?;
    // The native IG fallback supplies both current-generator terminal pairs.
    assert_eq!(editor.analysis_status().sources, ["I1", "IB", "Ig", "V"]);
    Ok(())
}

#[test]
fn nested_dc_and_repeat_use_real_core_values_without_document_edits() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    editor.sheet.place_pinned_with_value(
        "I",
        Point::new(44, 36),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, -16)),
        ],
        "1m",
    );
    let before = serde_json::to_value(editor.snapshot()).unwrap();
    let settings = DcTransferSettings {
        main: SweepSettings {
            input: "V1".into(),
            start: "0".into(),
            end: "4".into(),
            points: "3".into(),
            sweep_type: Spacing::Linear,
        },
        nested: SweepSettings {
            input: "I1".into(),
            start: "1m".into(),
            end: "100m".into(),
            points: "3".into(),
            sweep_type: Spacing::Logarithmic,
        },
        ..DcTransferSettings::default()
    };
    let result = run(&mut editor, AnalysisRequest::DcTransfer { settings })?;
    assert_eq!(result.domain, "sweep");
    assert_eq!(result.table.rows.len(), 3);
    let columns: Vec<_> = result
        .table
        .columns
        .iter()
        .enumerate()
        .filter(|(_, name)| name.starts_with("V(2) [I1="))
        .collect();
    assert_eq!(columns.len(), 3);
    let node_family: Vec<_> = columns.iter().map(|(index, _)| index - 1).collect();
    assert!(result.output_groups.contains(&node_family));
    assert!(result.curve_groups.is_empty());
    for (index, name) in columns {
        let current = name
            .split('=')
            .nth(1)
            .unwrap()
            .trim_end_matches(']')
            .parse::<f64>()
            .unwrap();
        for row in &result.table.rows {
            let expected = (row[0] / 1000.0 + current) / (1.0 / 1000.0 + 1.0 / 1000.0);
            assert!((row[index] - expected).abs() < 1e-8);
        }
    }
    assert_eq!(serde_json::to_value(editor.snapshot()).unwrap(), before);
    let repeated = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(repeated.table.rows, result.table.rows);
    assert_eq!(repeated.table.columns, result.table.columns);
    let id = editor
        .sheet
        .place_analysis_marker(
            tiara_circuit::schematic_document::NoteKind::Output,
            Point::new(44, 20),
            Point::new(12, 20),
        )
        .unwrap();
    editor.sheet.set_marker_label(id, "Difference::2".into())?;
    let measured = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(measured.curve_groups, [vec![0, 1, 2]]);
    assert_eq!(measured.output_groups, measured.curve_groups);
    assert_eq!(measured.table.columns.len(), 4);
    for (index, label) in measured.table.columns.iter().enumerate().skip(1) {
        assert!(label.starts_with("Difference::2 [I1="));
        let current = label
            .split('=')
            .nth(1)
            .unwrap()
            .trim_end_matches(']')
            .parse::<f64>()
            .unwrap();
        for row in &measured.table.rows {
            let tap = (row[0] / 1000.0 + current) / (1.0 / 1000.0 + 1.0 / 1000.0);
            assert!((row[index] - (tap - row[0])).abs() < 1e-8);
        }
    }
    Ok(())
}

#[test]
fn transient_initial_state_and_display_window_match_independent_rc_recurrence() -> Result<(), String>
{
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};

    let mut editor = Editor::default();
    editor.example();
    editor.sheet.place_pinned_with_value(
        "C",
        Point::new(44, 20),
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, 6)),
        ],
        "1u",
    );
    let settings = TransientSettings {
        start_display: "0".into(),
        end_display: "1m".into(),
        starting_point: StartingPoint::ZeroInitialValues,
        ..TransientSettings::default()
    };
    let result = run(
        &mut editor,
        AnalysisRequest::Transient {
            settings: settings.clone(),
        },
    )?;
    assert_eq!(result.domain, "time");
    let column = result
        .table
        .columns
        .iter()
        .position(|name| name == "V(2)")
        .ok_or("output column")?;
    assert!(result.table.rows[0][column].abs() < 1e-10);
    let ratio: f64 = 1e-6 / (500.0 * 1e-6);
    let expected = 5.0 * (1.0 - (1.0 + ratio).powi(-1000));
    assert!((result.table.rows.last().ok_or("transient rows")?[column] - expected).abs() < 1e-7);
    let integration = Some(TransientIntegration {
        method: TransientIntegrationMethod::Trapezoidal,
        order: 2,
    });
    let trapezoidal = run(
        &mut editor,
        AnalysisRequest::Transient {
            settings: TransientSettings {
                integration,
                ..settings.clone()
            },
        },
    )?;
    let first = 5.0 * ratio / (1.0 + ratio);
    let half = ratio * 0.5;
    let decay = (1.0 - half) / (1.0 + half);
    let expected = (first - 5.0).mul_add(decay.powi(999), 5.0);
    assert!((trapezoidal.table.rows[1][column] - first).abs() < 1e-9);
    assert!(
        (trapezoidal.table.rows.last().ok_or("trapezoidal rows")?[column] - expected).abs() < 1e-7
    );
    let repeated = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(repeated.table.rows, trapezoidal.table.rows);
    let gear = run(
        &mut editor,
        AnalysisRequest::Transient {
            settings: TransientSettings {
                integration: Some(TransientIntegration {
                    method: TransientIntegrationMethod::Gear,
                    order: 6,
                }),
                ..settings.clone()
            },
        },
    )?;
    let analytical = 5.0 * (1.0 - (-2.0_f64).exp());
    assert!((gear.table.rows.last().ok_or("Gear rows")?[column] - analytical).abs() < 4e-6);
    assert_eq!(
        run(&mut editor, AnalysisRequest::Repeat)?.table.rows,
        gear.table.rows
    );
    let operating = run(
        &mut editor,
        AnalysisRequest::Transient {
            settings: TransientSettings {
                starting_point: StartingPoint::CalculateOperatingPoint,
                start_display: "500u".into(),
                integration,
                ..settings
            },
        },
    )?;
    assert!(operating.table.rows[0][0] >= 500e-6 - 1e-12);
    assert!(
        operating
            .table
            .rows
            .iter()
            .all(|row| (row[column] - 5.0).abs() < 1e-8)
    );
    Ok(())
}

#[test]
fn external_transient_draw_excitation_preserves_response_samples() -> Result<(), String> {
    let Some(simulator) = Simulator::found() else {
        return Ok(());
    };
    let mut editor = Editor::default();
    editor.example();
    let source = editor.sheet.part_called("V1").ok_or("Missing source")?;
    editor.sheet.set_value(source, "PULSE(0 1 0 1u 1u 2u 8u)");
    let compute = |editor: &mut Editor, draw_excitation| {
        let mut prepared = editor.prepare_analysis(AnalysisRequest::Transient {
            settings: TransientSettings {
                end_display: "3u".into(),
                draw_excitation,
                ..TransientSettings::default()
            },
        })?;
        // PULSE now runs internally. Force the external path with an independent probe.
        prepared.netlist.lines.push("Bprobe 3 0 V=V(2)".into());
        prepared.execute_with_fallback(|deck, why| external_table(deck, why, Some(&simulator)))
    };
    let with = compute(&mut editor, true)?;
    let without = compute(&mut editor, false)?;
    assert_eq!(with.engine, "External simulator");
    let index = without.table.columns.len();
    assert_eq!(&with.table.columns[index..], ["Excitation V(V1)"]);
    assert_eq!(&with.table.columns[..index], &without.table.columns);
    assert_eq!(with.table.rows.len(), without.table.rows.len());
    for (with, without) in with.table.rows.iter().zip(&without.table.rows) {
        assert_eq!(&with[..index], without);
        assert!((with[index] - (with[0] / 1e-6).min(1.0)).abs() < 1e-8);
    }
    Ok(())
}

#[test]
fn transient_marker_measures_both_leads_without_replacing_excitation() -> Result<(), String> {
    use tiara_circuit::schematic_document::NoteKind;
    let mut editor = Editor::default();
    let snapshot = editor.example();
    let source = snapshot
        .parts
        .iter()
        .find(|part| part.label == "V1")
        .unwrap();
    editor.sheet.set_value(source.id, "PWL(0 0 1m 10 2m 0)");
    let id = editor
        .sheet
        .place_analysis_marker(NoteKind::Output, Point::new(44, 20), Point::new(12, 20))
        .unwrap();
    editor.sheet.set_marker_label(id, "Across::1".into())?;
    let request = AnalysisRequest::Transient {
        settings: TransientSettings {
            end_display: "2m".into(),
            draw_excitation: true,
            ..TransientSettings::default()
        },
    };
    let mut prepared = editor.prepare_analysis(request)?;
    let result = prepared.execute()?;
    let column = |name| {
        result
            .table
            .columns
            .iter()
            .position(|label| label == name)
            .unwrap()
    };
    let probe = column("Across::1");
    assert_eq!(result.curve_groups[0], [probe - 1]);
    let input = column("Excitation V(V1)");
    let mid = column("V(2)");
    for row in &result.table.rows {
        assert!(row[input].mul_add(-0.5, row[mid]).abs() < 1e-10);
        assert!(row[input].mul_add(0.5, row[probe]).abs() < 1e-10);
    }
    prepared
        .netlist
        .lines
        .push("X1 1 0 OWNED_SUBCIRCUIT".into());
    let external = prepared.execute_with_fallback(|_, _| {
        Ok(Table {
            columns: vec!["time".into(), "V(2)".into(), "V(1)".into()],
            rows: vec![vec![0.0, 0.0, 0.0], vec![0.001, 3.0, 10.0]],
        })
    })?;
    assert_eq!(
        external.table.columns,
        ["time", "V(2)", "V(1)", "Across::1", "Excitation V(V1)"]
    );
    assert_eq!(external.table.rows[1], [0.001, 3.0, 10.0, -7.0, 10.0]);
    Ok(())
}

#[test]
fn transient_publishes_and_repeats_a_wire_connected_pwl_source() -> Result<(), String> {
    use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};

    let mut editor = Editor::default();
    let snapshot = editor.example();
    let source = snapshot
        .parts
        .iter()
        .find(|part| part.label == "V1")
        .ok_or("voltage source")?;
    editor.edit(crate::Edit::Value {
        id: source.id.number(),
        value: "DC 4 PWL(0 0 1m 10 2m 0)".into(),
    })?;
    let integration = TransientIntegration {
        method: TransientIntegrationMethod::Gear,
        order: 6,
    };
    let settings = TransientSettings {
        end_display: "2m".into(),
        integration: Some(integration),
        ..TransientSettings::default()
    };
    let run_result = run(
        &mut editor,
        AnalysisRequest::Transient {
            settings: settings.clone(),
        },
    )?;
    assert_eq!(run_result.engine, "Built-in solver");
    let output = run_result
        .table
        .columns
        .iter()
        .position(|name| name == "V(2)")
        .ok_or("divider output")?;
    let excitation = run_result
        .table
        .columns
        .iter()
        .position(|name| name == "Excitation V(V1)")
        .ok_or("excitation curve")?;
    let (initial, rows) = run_result
        .table
        .rows
        .split_first()
        .ok_or("transient rows")?;
    assert!((initial[output] - 4.0 / 2.0).abs() < 1e-10);
    assert!((initial[excitation] - 4.0).abs() < 1e-10);
    for row in rows {
        let fraction = 1.0 - (row[0] / 1e-3 - 1.0).abs();
        let drive = 10.0 * fraction;
        assert!((row[output] - drive / 2.0).abs() < 1e-10);
        assert!((row[excitation] - drive).abs() < 1e-10);
    }
    let repeated = editor.prepare_analysis(AnalysisRequest::Repeat)?;
    let Plan::Transient { analysis, .. } = repeated.plan else {
        return Err("Repeat lost the transient plan".into());
    };
    assert_eq!(analysis.transient_integration(), Some(integration));
    let repeated = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(repeated.table.rows, run_result.table.rows);
    assert_eq!(repeated.table.columns, run_result.table.columns);

    let hidden = run(
        &mut editor,
        AnalysisRequest::Transient {
            settings: TransientSettings {
                draw_excitation: false,
                ..settings.clone()
            },
        },
    )?;
    assert_eq!(hidden.table.columns, run_result.table.columns[..excitation]);
    assert_eq!(hidden.table.rows.len(), run_result.table.rows.len());
    for (with, without) in run_result.table.rows.iter().zip(&hidden.table.rows) {
        assert_eq!(&with[..excitation], without);
    }
    let repeated = run(&mut editor, AnalysisRequest::Repeat)?;
    assert_eq!(repeated.table.columns, hidden.table.columns);
    assert_eq!(repeated.table.rows, hidden.table.rows);

    let error = editor
        .prepare_analysis(AnalysisRequest::Transient {
            settings: TransientSettings {
                integration: Some(TransientIntegration {
                    order: 7,
                    ..integration
                }),
                ..settings
            },
        })
        .unwrap_err();
    assert!(
        error.contains("Gear integration order must be between 1 and 6"),
        "{error}"
    );
    Ok(())
}

#[test]
fn invalid_requests_and_stale_publication_preserve_the_last_successful_run() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let previous = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let prepared = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    assert_eq!(previous.domain, "point");
    let result = prepared.execute()?;
    let id = editor.sheet.document().parts()[1].id;
    editor.sheet.set_value(id, "2k");
    assert!(
        editor
            .finish_analysis(&prepared, result)
            .unwrap_err()
            .contains("changed during analysis")
    );
    let invalid = DcTransferSettings {
        main: SweepSettings {
            input: "V1".into(),
            points: "1".into(),
            ..SweepSettings::default()
        },
        ..DcTransferSettings::default()
    };
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::DcTransfer { settings: invalid })
            .is_err()
    );
    assert_eq!(
        editor.analysis_status().result.unwrap().table.rows,
        previous.table.rows
    );
    assert!(editor.analysis_status().can_repeat);
    assert_eq!(editor.analysis_status().pages.len(), 1);
    assert_eq!(editor.analysis_status().pages[0].id, previous.id);
    editor.native_file = true;
    assert_eq!(
        editor
            .prepare_analysis(AnalysisRequest::OperatingPoint)
            .err()
            .as_deref(),
        Some("The native circuit settings are unavailable.")
    );
    assert_eq!(
        editor.analysis_status().result.unwrap().table.rows,
        previous.table.rows
    );
    Ok(())
}

#[test]
fn incomplete_or_nonfinite_tables_cannot_be_published() {
    for table in [
        Table::default(),
        Table {
            columns: vec!["time".into(), "V(1)".into()],
            rows: vec![vec![0.0]],
        },
        Table {
            columns: vec!["time".into()],
            rows: vec![vec![f64::NAN]],
        },
    ] {
        assert!(validate_table(&table).is_err());
    }
}

#[test]
fn active_macro_is_solved_and_a_scope_change_invalidates_its_pending_result() -> Result<(), String>
{
    let mut editor = Editor::default();
    editor.example();
    let previous = run(&mut editor, AnalysisRequest::OperatingPoint)?;
    let body = editor.sheet.document().clone();
    let mut parent = tiara_circuit::schematic_document::Sheet::default();
    let instance = parent.place("U", Point::new(0, 0));
    assert!(parent.set_macro_body(instance, body));
    parent.select(instance, false);
    assert!(parent.enter_macro());
    editor.sheet = parent;
    let prepared = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let result = prepared.execute()?;
    assert_eq!(result.table.columns, previous.table.columns);
    assert_eq!(result.table.rows, previous.table.rows);
    assert!(editor.sheet.leave_macro());
    assert!(
        editor
            .finish_analysis(&prepared, result)
            .unwrap_err()
            .contains("changed during analysis")
    );
    assert_eq!(
        editor.analysis_status().result.unwrap().table.rows,
        previous.table.rows
    );
    Ok(())
}

#[test]
fn external_fallback_receives_the_original_request_only_after_a_builtin_refusal()
-> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let mut prepared = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let built_in =
        prepared.execute_with_fallback(|_, _| panic!("The divider needs no external engine"))?;
    assert_eq!(built_in.engine, "Built-in solver");
    prepared
        .netlist
        .lines
        .push("X1 1 0 OWNED_SUBCIRCUIT".into());
    let external = prepared.execute_with_fallback(|netlist, reason| {
        assert!(reason.contains("X1"));
        assert!(matches!(netlist.asking, Some(Analysis::OperatingPoint)));
        assert!(
            netlist
                .lines
                .iter()
                .any(|line| line == "X1 1 0 OWNED_SUBCIRCUIT")
        );
        Ok(Table {
            columns: vec!["V(1)".into()],
            rows: vec![vec![2.5]],
        })
    })?;
    assert_eq!(external.engine, "External simulator");
    assert!((external.table.rows[0][0] - 10.0 / 4.0).abs() < 1e-12);
    let refusal = prepared
        .execute_with_fallback(|_, _| Err("Owned engine refused".into()))
        .unwrap_err();
    assert!(refusal.contains("Owned engine refused"));
    assert!(editor.analysis_status().result.is_none());
    Ok(())
}

#[test]
fn ac_time_function_reconstructs_steady_state_and_repeats_in_either_basis() -> Result<(), String> {
    use tiara_circuit::schematic_document::NoteKind;

    let mut editor = Editor::default();
    let snapshot = editor.example();
    let source = snapshot
        .parts
        .iter()
        .find(|part| part.kind == "V")
        .ok_or("Missing source")?;
    let [positive, negative] = source.joins().try_into().map_err(|_| "Missing terminals")?;
    editor
        .sheet
        .place_analysis_marker(NoteKind::Output, positive, negative)
        .ok_or("Missing output")?;
    editor.sheet.set_value(source.id, "SIN(0 3 1k 0 0 90)");
    for (basis, request) in [
        (
            AcBaseFunction::Cosine,
            AnalysisRequest::AcTimeFunction { cycles: 2 },
        ),
        (AcBaseFunction::Sine, AnalysisRequest::Repeat),
    ] {
        let prepared = editor
            .prepare_analysis(request)?
            .with_ac_base_function(basis);
        let result = editor.finish_analysis(&prepared, prepared.execute()?)?;
        assert_eq!(result.domain, "time");
        assert!(result.phasor_diagram.is_none());
        assert_eq!(result.table.rows.len(), 257);
        for (i, row) in (0..=256).zip(&result.table.rows) {
            let time = f64::from(i) / 128_000.0;
            assert!((row[0] - time).abs() < 1e-14);
            assert!(
                3.0_f64
                    .mul_add(-(std::f64::consts::TAU * 1000.0 * time).cos(), row[1])
                    .abs()
                    < 1e-9
            );
        }
    }
    let pending = editor.prepare_analysis(AnalysisRequest::Repeat)?;
    let old = pending.execute()?;
    editor.sheet.set_value(source.id, "PWL(0 0 1m 1)");
    assert!(editor.finish_analysis(&pending, old).is_err());
    let failure = editor
        .prepare_analysis(AnalysisRequest::Repeat)
        .unwrap_err();
    assert!(failure.contains(&source.label), "{failure}");
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::AcTimeFunction { cycles: 0 })
            .is_err()
    );
    Ok(())
}
