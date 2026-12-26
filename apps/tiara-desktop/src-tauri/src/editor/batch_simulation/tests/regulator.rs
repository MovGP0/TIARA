use super::{AnalysisRequest, BatchAnalysis, Editor};
use tiara_circuit::macro_interface::{Interface, PinBinding, Source};
use tiara_circuit::schematic_document::{Document, NoteKind, Pin, Point, WireKind};
use tiara_circuit::spice_netlist;
use tiara_simulation::analysis_request::{AcTransferSettings, TransientSettings};

// The return node has a 1k load and sinks 2 mS * V(feedback). VAC
// closes the feedback path, with zero DC voltage and unit AC voltage.
// The switching model also injects the clock waveform at 1 S.
fn regulator() -> Result<Editor, String> {
    let mut editor = Editor::default();
    let sheet = &mut editor.sheet;
    let names = ["return", "feedback", "gnd", "clock"];
    let text = ".subckt dual return feedback gnd clock params: TR_Mode=0\nGfb return gnd feedback gnd 2m\nGsw return gnd clock gnd {tr_mode}\n.ends dual\n";
    let body = Document::default().with_macro_interface(Interface {
        name: "Dual".into(),
        source: Source::Spice {
            library: "synthetic.lib".into(),
            model: "dual".into(),
            defaults: "TR_Mode=0".into(),
            link: None,
            embedded: Some(text.into()),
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
    sheet.place_pinned_with_value("V", Point::new(16, 0), pair(8), "DC 0 AC 1");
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
    sheet.place_analysis_marker(NoteKind::Input, Point::new(2, 8), Point::new(2, 16));
    sheet.place_analysis_marker(NoteKind::Output, Point::new(4, 0), Point::new(4, 16));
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
