use super::{AnalysisRequest, BatchAnalysis, Editor};
use tiara_circuit::macro_interface::{Interface, PinBinding, Source};
use tiara_circuit::schematic_document::{Document, NoteKind, Pin, Point, WireKind};
use tiara_circuit::spice_netlist;
use tiara_simulation::analysis_request::{AcTransferSettings, TransientSettings};

fn native_selector() -> Result<Editor, String> {
    use tiara_circuit::global_parameters::{GlobalParameterRow, GlobalParameters};
    let mut editor = Editor::default();
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/divider.tsc");
    let opened = editor.open(&path)?;
    let supply = opened
        .parts
        .iter()
        .find(|part| part.kind == "VS")
        .ok_or("Missing supply")?;
    editor.sheet.set_global_parameters(GlobalParameters {
        rows: vec![
            GlobalParameterRow::new("Bias", "8", true),
            GlobalParameterRow::new("TR_MODE", "0", true),
        ],
        ..GlobalParameters::default()
    });
    editor.edit(crate::Edit::Value {
        id: supply.id.number(),
        value: "Bias + TR_MODE".into(),
    })?;
    Ok(editor)
}

#[test]
fn native_regulator_mode_changes_the_ordinary_and_batch_solution() -> Result<(), String> {
    let mut editor = native_selector()?;
    let node = spice_netlist::node_at(editor.sheet.document(), Point::new(22, 12))
        .ok_or("Missing divider output")?;
    let column = format!("V({node})");
    for (batch, switching) in [(false, true), (true, false), (true, true), (false, false)] {
        let prepared = if batch {
            let dialog = editor.open_batch_simulation()?;
            let mut draft = dialog.settings;
            assert_ne!(draft.transient.use_switch_model, switching);
            draft.transient.use_switch_model = switching;
            draft.transient.max_step = Some("1u".into());
            draft.transient.end_display = "1m".into();
            draft.included.transient = true;
            let issues = editor.accept_batch_simulation(&dialog.session, draft)?;
            assert!(issues.is_empty(), "{issues:?}");
            let mut batch = editor.take_batch_simulation(&dialog.session)?;
            batch.validate_source(&editor)?;
            let (kind, request) = batch.requests.pop().ok_or("Missing transient request")?;
            assert_eq!(kind, BatchAnalysis::Transient);
            editor.prepare_batch_analysis(request)?
        } else {
            let mut settings = editor.native_transient_settings()?;
            settings.use_switch_model = switching;
            settings.max_step = Some("1u".into());
            settings.end_display = "1m".into();
            editor.prepare_analysis(AnalysisRequest::Transient { settings })?
        };
        let result = prepared.execute()?;
        let index = result
            .table
            .columns
            .iter()
            .position(|name| name == &column)
            .ok_or_else(|| format!("Missing {column} in {:?}", result.table.columns))?;
        // The global selector drives an independent 8 or 9 V supply
        // across the fixture's series 2 ohm and shunt 8 ohm resistors.
        let expected = (8.0 + f64::from(switching)) * 8.0 / (2.0 + 8.0);
        assert!(result.table.rows.len() > 2);
        for sample in &result.table.rows {
            assert!((sample[index] - expected).abs() < 1e-9, "{sample:?}");
        }
        editor.finish_analysis(&prepared, result)?;
        assert_eq!(
            editor.native_transient_settings()?.use_switch_model,
            switching
        );
    }
    Ok(())
}

#[test]
fn native_batch_ac_result_preserves_the_source_and_saved_sweep() -> Result<(), String> {
    let mut editor = Editor::default();
    let path = std::path::Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    editor.open(&path)?;
    let original = editor.native_ac_transfer_settings()?;
    let dialog = editor.open_batch_simulation()?;
    assert_eq!(dialog.settings.ac_transfer, original);
    let mut draft = dialog.settings;
    draft.ac_transfer.points = "41".into();
    draft.ac_transfer.start_frequency = "10k".into();
    draft.ac_transfer.end_frequency = "1meg".into();
    draft.included.ac_transfer = true;
    draft.included.dc_transfer = true;
    let issues = editor.accept_batch_simulation(&dialog.session, draft)?;
    assert!(issues.is_empty(), "{issues:?}");
    let mut batch = editor.take_batch_simulation(&dialog.session)?;
    let (kind, request) = batch.requests.remove(0);
    assert_eq!(kind, BatchAnalysis::AcTransfer);
    let prepared = editor.prepare_batch_analysis(request)?;
    let pages = prepared.execute_pages()?;
    assert!(!pages.is_empty());
    editor.finish_analysis_pages(&prepared, pages)?;
    batch.validate_source(&editor)?;
    assert_eq!(batch.requests[0].0, BatchAnalysis::DcTransfer);
    assert_eq!(editor.native_ac_transfer_settings()?, original);
    assert!(!editor.snapshot().modified);
    Ok(())
}

#[test]
fn native_regulator_rejects_bad_syntax_but_saves_the_selector_before_a_range_veto()
-> Result<(), String> {
    let mut editor = native_selector()?;
    let mut settings = editor.native_transient_settings()?;
    settings.use_switch_model = true;
    settings.end_display = "bad".into();
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::Transient {
                settings: settings.clone()
            })
            .is_err()
    );
    assert!(!editor.native_transient_settings()?.use_switch_model);
    settings.end_display.clone_from(&settings.start_display);
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::Transient { settings })
            .is_err()
    );
    assert!(editor.native_transient_settings()?.use_switch_model);
    editor.edit(crate::Edit::Undo {})?;
    assert!(!editor.native_transient_settings()?.use_switch_model);
    editor.edit(crate::Edit::Redo {})?;
    let path = crate::editor::editor_tests::test_file("native-regulator-mode.tsc")
        .map_err(|why| why.to_string())?;
    editor.save(&path)?;
    let loaded = editor.open(&path);
    std::fs::remove_file(path).map_err(|why| why.to_string())?;
    loaded?;
    let dialog = editor.open_batch_simulation()?;
    let mut draft = dialog.settings;
    assert!(draft.transient.use_switch_model);
    draft.transient.use_switch_model = false;
    draft.transient.end_display = "0".into();
    let issues = editor.accept_batch_simulation(&dialog.session, draft.clone())?;
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0].analysis, BatchAnalysis::Transient);
    assert!(!editor.native_transient_settings()?.use_switch_model);
    draft.transient.end_display = "1m".into();
    assert!(
        editor
            .accept_batch_simulation(&dialog.session, draft)?
            .is_empty()
    );
    editor
        .take_batch_simulation(&dialog.session)?
        .validate_source(&editor)?;
    assert_eq!(
        editor.sheet.document().global_parameters().rows[0].value,
        "8"
    );
    Ok(())
}

// The return node has a 1k load and sinks 2 mS * V(feedback). VAC
// closes the feedback path, with zero DC voltage and unit AC voltage.
// The switching model also injects the clock waveform at 1 S.
fn regulator() -> Result<Editor, String> {
    feedback_circuit("")
}

fn feedback_circuit(probes: &str) -> Result<Editor, String> {
    let mut editor = Editor::default();
    let sheet = &mut editor.sheet;
    let names = ["return", "feedback", "gnd", "clock"];
    let text = ".subckt dual return feedback gnd clock params: TR_Mode=0\nGfb return gnd feedback gnd 2m\nGsw return gnd clock gnd {tr_mode}\n.ends dual\n";
    let injection = if probes.is_empty() {
        ""
    } else {
        "Vinject return feedback DC 0 AC 2 35\n"
    };
    let body = Document::default().with_macro_interface(Interface {
        name: "Dual".into(),
        source: Source::Spice {
            library: "synthetic.lib".into(),
            model: "dual".into(),
            defaults: "TR_Mode=0".into(),
            link: None,
            embedded: Some(
                text.replace(".ends dual", &format!("{injection}{probes}\n.ends dual"))
                    .into(),
            ),
        },
        terminals: names.map(str::to_owned).to_vec(),
        pins: names
            .iter()
            .enumerate()
            .map(|(terminal, name)| PinBinding {
                name: (*name).into(),
                terminal,
            })
            .collect(),
        library: None,
        device: None,
        layout: None,
    })?;
    let mut pins = Vec::new();
    for (name, y) in names.into_iter().zip([0, 8, 16, 24]) {
        for (start, end) in [(0, 8), (8, 12), (12, 16)] {
            sheet.draw_wire(Point::new(start, y), Point::new(end, y), WireKind::Wire);
        }
        pins.push(Pin::new(name, Point::new(0, y)));
    }
    sheet.place_macro(body, pins, Point::new(0, 0))?;
    let pair = |dy| {
        vec![
            Pin::new("1", Point::new(0, 0)),
            Pin::new("2", Point::new(0, dy)),
        ]
    };
    if probes.is_empty() {
        sheet.place_pinned_with_value("V", Point::new(16, 0), pair(8), "DC 0 AC 1");
    }
    sheet.place_pinned_with_value(
        "V",
        Point::new(16, 24),
        pair(-8),
        "DC 0 AC 0 PULSE(0 1m 100n 1n 1n 400n 1u)",
    );
    sheet.place_pinned_with_value("R", Point::new(12, 0), pair(16), "1k");
    sheet.place_pinned(
        "GND",
        Point::new(8, 16),
        vec![Pin::new("1", Point::new(0, 0))],
    );
    if probes.is_empty() {
        sheet.place_analysis_marker(NoteKind::Input, Point::new(2, 8), Point::new(2, 16));
        sheet.place_analysis_marker(NoteKind::Output, Point::new(4, 0), Point::new(4, 16));
    }
    Ok(editor)
}

#[test]
fn regulator_modes_and_series_loop_gain_match_in_dialog_and_batch() -> Result<(), String> {
    let mut editor = regulator()?;
    let returned = spice_netlist::output_markers(editor.sheet.document())?[0].expression();
    let transient = TransientSettings {
        draw_excitation: false,
        use_switch_model: true,
        ..TransientSettings::default()
    };
    let ac = AcTransferSettings {
        loop_gain_only: true,
        ..AcTransferSettings::default()
    };
    let average = editor
        .prepare_analysis(AnalysisRequest::Transient {
            settings: TransientSettings {
                use_switch_model: false,
                ..transient.clone()
            },
        })?
        .execute()?;
    let index = average
        .table
        .columns
        .iter()
        .position(|name| *name == returned)
        .ok_or("Missing return node")?;
    assert!(
        average
            .table
            .rows
            .iter()
            .all(|row| row[index].abs() < 1e-10)
    );
    let switching = editor
        .prepare_analysis(AnalysisRequest::Transient {
            settings: transient,
        })?
        .execute()?;
    let conductance = 1.0 / 1000.0 + 0.002;
    assert!((switching.table.rows[250][index] + 0.001 / conductance).abs() < 1e-8);
    assert!(switching.table.rows[800][index].abs() < 1e-10);
    let gain = editor
        .prepare_analysis(AnalysisRequest::AcTransfer { settings: ac })?
        .execute()?;
    assert_eq!(
        gain.table.columns,
        ["frequency", "H(Loop Gain)", "P(Loop Gain)"]
    );
    for row in &gain.table.rows {
        assert!(0.002_f64.mul_add(-1000.0, row[1]).abs() < 1e-8);
        assert!((row[2].abs() - 180.0).abs() < 1e-8);
    }
    let dialog = editor.open_batch_simulation()?;
    let mut settings = dialog.settings;
    assert!(settings.ac_transfer.loop_gain_only && settings.transient.use_switch_model);
    settings.included.ac_transfer = true;
    settings.included.transient = true;
    let issues = editor.accept_batch_simulation(&dialog.session, settings)?;
    assert!(issues.is_empty(), "{issues:?}");
    let requests = editor.take_batch_simulation(&dialog.session)?.requests;
    assert_eq!(requests.len(), 2);
    for (kind, request) in requests {
        let run = editor.prepare_captured_analysis(request)?.execute()?;
        let expected = if kind == BatchAnalysis::Transient {
            &switching
        } else {
            &gain
        };
        assert_eq!(run.table.rows, expected.table.rows);
    }
    Ok(())
}

#[test]
fn regulator_choices_survive_range_veto_but_parser_errors_interrupt_collection()
-> Result<(), String> {
    let mut editor = regulator()?;
    let before = editor.analysis_settings.clone();
    let averaged = editor.netlist();
    let mut transient = before.transient.clone();
    transient.use_switch_model = true;
    transient.start_display = "invalid".into();
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::Transient {
                settings: transient.clone()
            })
            .is_err()
    );
    assert_eq!(editor.analysis_settings, before);
    assert_eq!(editor.netlist(), averaged);
    transient.start_display.clone_from(&transient.end_display);
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::Transient {
                settings: transient
            })
            .is_err()
    );
    let mut ac = before.ac_transfer.clone();
    ac.loop_gain_only = true;
    ac.start_frequency.clone_from(&ac.end_frequency);
    assert!(
        editor
            .prepare_analysis(AnalysisRequest::AcTransfer { settings: ac })
            .is_err()
    );
    let mut expected = before.clone();
    expected.transient.use_switch_model = true;
    expected.ac_transfer.loop_gain_only = true;
    assert_eq!(editor.analysis_status().settings, Some(expected));
    assert_ne!(editor.netlist(), averaged);
    let dialog = editor.open_batch_simulation()?;
    let mut draft = dialog.settings;
    draft.transient.use_switch_model = false;
    draft.transient.end_display = "0".into();
    draft.ac_transfer.loop_gain_only = false;
    draft.ac_transfer.end_frequency = "1".into();
    let issues = editor.accept_batch_simulation(&dialog.session, draft)?;
    assert_eq!(issues.len(), 2);
    editor.cancel_batch_simulation(&dialog.session);
    let reopened = editor.open_batch_simulation()?;
    assert_eq!(reopened.settings.transient, before.transient);
    assert_eq!(reopened.settings.ac_transfer, before.ac_transfer);
    assert_eq!(editor.netlist(), averaged);
    Ok(())
}

#[test]
fn regulator_requests_refuse_missing_bindings() {
    let mut editor = Editor::default();
    editor.example();
    let ac = AcTransferSettings {
        loop_gain_only: true,
        ..AcTransferSettings::default()
    };
    let error = editor
        .prepare_analysis(AnalysisRequest::AcTransfer { settings: ac })
        .unwrap_err();
    assert!(error.contains("loop-gain probe"), "{error}");
    let transient = TransientSettings {
        use_switch_model: true,
        ..TransientSettings::default()
    };
    let error = editor
        .prepare_analysis(AnalysisRequest::Transient {
            settings: transient,
        })
        .unwrap_err();
    assert!(error.contains("TR_Mode"), "{error}");
}

const PAIR: &str = "RloopgainIN feedback gnd 10k\nRLoopGainOut return gnd 10k";

#[test]
fn paired_macro_probes_include_both_loads_in_ordinary_and_batch_gain() -> Result<(), String> {
    let mut editor = feedback_circuit(PAIR)?;
    assert!(editor.load_loop_gain_preference(None));
    let dialog = editor.open_batch_simulation()?;
    let mut draft = dialog.settings;
    assert!(draft.ac_transfer.loop_gain_only);
    draft.included.ac_transfer = true;
    let ordinary = editor
        .prepare_analysis(AnalysisRequest::AcTransfer {
            settings: draft.ac_transfer.clone(),
        })?
        .execute()?;
    let expected = (0.002 + 1.0 / 10_000.0) / (1.0 / 1000.0 + 1.0 / 10_000.0);
    assert_eq!(
        ordinary.table.columns,
        ["frequency", "H(Loop Gain)", "P(Loop Gain)"]
    );
    assert!(!ordinary.table.rows.is_empty());
    for row in &ordinary.table.rows {
        assert!((row[1] - expected).abs() < 1e-8, "{row:?}");
        assert!((row[2].abs() - 180.0).abs() < 1e-8);
    }
    let issues = editor.accept_batch_simulation(&dialog.session, draft)?;
    assert!(issues.is_empty(), "{issues:?}");
    let (_, request) = editor
        .take_batch_simulation(&dialog.session)?
        .requests
        .into_iter()
        .find(|(kind, _)| *kind == BatchAnalysis::AcTransfer)
        .ok_or("Missing AC request")?;
    let batch = editor.prepare_batch_analysis(request)?.execute()?;
    assert_eq!(batch.table.rows, ordinary.table.rows);
    Ok(())
}

#[test]
fn rejects_partial_or_disconnected_named_probes() -> Result<(), String> {
    for probes in [
        "RLoopGainOut return gnd 1k",
        "RLoopGainIn feedback gnd 1k\nRLoopGainOut clock gnd 1k",
        "RLoopGainIn feedback clock 1k\nRLoopGainOut return gnd 1k",
    ] {
        let mut editor = feedback_circuit(probes)?;
        assert!(!editor.load_loop_gain_preference(Some(true)));
        assert!(
            !editor
                .open_batch_simulation()?
                .settings
                .ac_transfer
                .loop_gain_only
        );
        let error = editor
            .prepare_analysis(AnalysisRequest::AcTransfer {
                settings: AcTransferSettings {
                    loop_gain_only: true,
                    ..AcTransferSettings::default()
                },
            })
            .unwrap_err();
        assert!(error.contains("loop-gain probe"), "{error}");
    }
    Ok(())
}

#[test]
fn saved_loop_gain_choice_survives_range_veto_and_batch_reopen() -> Result<(), String> {
    use crate::EditorPreferences;
    let directory = tempfile::tempdir().map_err(|why| why.to_string())?;
    let path = directory.path().join("editor.json");
    let mut prefs = EditorPreferences::read(&path);
    let mut editor = feedback_circuit(PAIR)?;
    editor.load_loop_gain_preference(prefs.loop_gain_only());
    let mut settings = AcTransferSettings {
        start_frequency: "bad".into(),
        ..AcTransferSettings::default()
    };
    assert!(
        editor
            .prepare_analysis_saving(
                AnalysisRequest::AcTransfer {
                    settings: settings.clone()
                },
                |value| prefs.set_loop_gain_only(value)
            )
            .is_err()
    );
    assert!(!path.exists());
    settings.start_frequency.clone_from(&settings.end_frequency);
    assert!(
        editor
            .prepare_analysis_saving(AnalysisRequest::AcTransfer { settings }, |value| prefs
                .set_loop_gain_only(value))
            .is_err()
    );
    let mut prefs = EditorPreferences::read(&path);
    assert_eq!(prefs.loop_gain_only(), Some(false));
    let mut second = feedback_circuit(PAIR)?;
    second.load_loop_gain_preference(prefs.loop_gain_only());
    let dialog = second.open_batch_simulation()?;
    let mut draft = dialog.settings;
    assert!(!draft.ac_transfer.loop_gain_only);
    draft.ac_transfer.loop_gain_only = true;
    draft.ac_transfer.end_frequency = "1".into();
    let issues = second.accept_batch_simulation_saving(&dialog.session, draft, |value| {
        prefs.set_loop_gain_only(value)
    })?;
    assert_eq!(issues.len(), 1);
    let saved = EditorPreferences::read(&path).loop_gain_only();
    assert_eq!(saved, Some(true));
    let mut third = regulator()?;
    third.load_loop_gain_preference(saved);
    assert!(third.analysis_settings.ac_transfer.loop_gain_only);
    let mut unrelated = Editor::default();
    unrelated.example();
    unrelated.analysis_settings.ac_transfer.loop_gain_only = true;
    assert!(!unrelated.load_loop_gain_preference(saved));
    assert!(!unrelated.analysis_settings.ac_transfer.loop_gain_only);
    Ok(())
}
