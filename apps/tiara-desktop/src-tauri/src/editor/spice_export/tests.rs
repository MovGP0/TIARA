use super::*;
use crate::{AnalysisRequest, Edit, Workspace};
use tiara_circuit::schematic_document::Point;
use tiara_simulation::analysis_request::{
    AcTransferSettings, DcTransferSettings, TransientSettings,
};

#[test]
fn simplis_transient_writes_its_own_syntax_and_preserves_editor_and_settings() {
    let mut editor = editor();
    editor
        .prepare_analysis(AnalysisRequest::Transient {
            settings: TransientSettings {
                starting_point:
                    tiara_simulation::analysis_request::StartingPoint::ZeroInitialValues,
                ..Default::default()
            },
        })
        .unwrap();
    let prepared = prepare(
        &mut editor,
        SpiceExportOptions {
            target: SpiceTarget::Simplis,
            ..Default::default()
        },
    );
    assert_eq!(prepared.suggested_name, "Divider.simplis.cir");
    let before = snapshot(&editor);
    let settings = serde_json::to_value(editor.analysis_status()).unwrap();
    let output = TestFile::new("cir");
    let mut progress = Progress::default();
    editor
        .export_spice(&prepared, Some(&output.0), &mut progress)
        .unwrap();
    let text = std::fs::read_to_string(&output.0).unwrap();
    assert!(text.starts_with("* Divider (Simplis format)\n"));
    let transient = text
        .lines()
        .find(|line| line.starts_with(".TRAN "))
        .unwrap();
    assert_eq!(transient.split_whitespace().count(), 3);
    assert!(text.contains("PSP_NPT=1001") && text.contains("\n.PRINT ALL\n"));
    let source = text.lines().find(|line| line.starts_with("V1 ")).unwrap();
    assert_eq!(source.split_whitespace().nth(3), Some("DC"));
    assert!(!text.contains("UIC") && !text.contains(".POP") && !text.contains(".DC"));
    assert_eq!(snapshot(&editor), before);
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        settings
    );
    assert_eq!(progress.0, ["Exporting...", "closed"]);
}

#[test]
fn simplis_ac_cancellation_error_and_correction_keep_the_existing_output() {
    let mut editor = editor();
    let info = editor
        .open_spice_export_named("Divider.tsm".into(), true)
        .unwrap();
    let options = SpiceExportOptions {
        target: SpiceTarget::Simplis,
        ac_transfer: true,
        ..no_analysis()
    };
    let output = TestFile::new("cir");
    std::fs::write(&output.0, "keep this circuit").unwrap();
    let before = snapshot(&editor);
    let mut progress = Progress::default();
    let prepared = editor
        .prepare_spice_export(&info.session, options, Path::new(""))
        .unwrap();
    assert!(
        editor
            .export_spice(&prepared, None, &mut progress)
            .unwrap()
            .is_none()
    );
    assert!(progress.0.is_empty());
    let prepared = editor
        .prepare_spice_export(&info.session, options, Path::new(""))
        .unwrap();
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut progress)
            .unwrap_err()
            .contains("POP")
    );
    assert_eq!(
        std::fs::read_to_string(&output.0).unwrap(),
        "keep this circuit"
    );
    assert_eq!(snapshot(&editor), before);
    assert_eq!(progress.0, ["Exporting...", "closed"]);
    let corrected = editor
        .prepare_spice_export(
            &info.session,
            SpiceExportOptions {
                ac_transfer: false,
                transient: true,
                ..options
            },
            Path::new(""),
        )
        .unwrap();
    editor
        .export_spice(&corrected, Some(&output.0), &mut progress)
        .unwrap();
    let text = std::fs::read_to_string(&output.0).unwrap();
    assert!(text.contains("\n.TRAN ") && !text.contains(".AC") && !text.contains(".POP"));
    assert_eq!(snapshot(&editor), before);
}

struct TestFile(PathBuf);

#[test]
fn simplis_written_capacitor_initial_voltage_comes_from_the_actual_divider() {
    use tiara_circuit::schematic_document::{Pin, WireKind};
    let mut editor = editor();
    let resistor = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "R2")
        .unwrap();
    let endpoints = resistor
        .pin_places()
        .into_iter()
        .map(|(name, point)| (name.to_owned(), point))
        .collect::<Vec<_>>();
    let definition = tiara_circuit::draft_symbols::definition("C").unwrap();
    let pins = definition
        .pins
        .iter()
        .map(|pin| Pin::new(&pin.name, Point::new(pin.x, pin.y)))
        .collect();
    let capacitor = editor
        .sheet
        .place_pinned_with_value("C", Point::new(70, 23), pins, "100n");
    let terminals = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.id == capacitor)
        .unwrap()
        .pin_places()
        .into_iter()
        .map(|(name, point)| (name.to_owned(), point))
        .collect::<Vec<_>>();
    for (pin, from) in terminals {
        let to = endpoints.iter().find(|(name, _)| *name == pin).unwrap().1;
        editor.sheet.draw_wire(from, to, WireKind::Wire);
    }
    let value = |label: &str| {
        tiara_circuit::expression::evaluate(
            &editor
                .sheet
                .document()
                .parts()
                .iter()
                .find(|part| part.label == label)
                .unwrap()
                .value,
        )
        .unwrap()
    };
    let expected = value("V1") * value("R2") / (value("R1") + value("R2"));
    let prepared = prepare(
        &mut editor,
        SpiceExportOptions {
            target: SpiceTarget::Simplis,
            ..no_analysis()
        },
    );
    let before = snapshot(&editor);
    let output = TestFile::new("cir");
    editor
        .export_spice(&prepared, Some(&output.0), &mut Progress::default())
        .unwrap();
    let text = std::fs::read_to_string(&output.0).unwrap();
    let initial = text
        .lines()
        .find(|line| line.starts_with("C1 "))
        .unwrap()
        .split_whitespace()
        .find_map(|field| field.strip_prefix("IC="))
        .unwrap()
        .parse::<f64>()
        .unwrap();
    assert!((initial - expected).abs() < 1e-10);
    assert!(!text.contains(".TRAN") && !text.contains(".PRINT"));
    assert_eq!(snapshot(&editor), before);
}

impl TestFile {
    fn new(extension: &str) -> Self {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../.temp");
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder.join(format!(
            "spice-output-{}-{}.{}",
            std::process::id(),
            token(),
            extension
        )))
    }
}

impl Drop for TestFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

#[derive(Default)]
struct Progress(Vec<String>);

impl ProgressReporter for Progress {
    fn show(&mut self, caption: &str) {
        self.0.push(caption.into());
    }

    fn close(&mut self) {
        self.0.push("closed".into());
    }
}

fn editor() -> Editor {
    let mut editor = Editor::default();
    editor.example();
    editor
}

fn no_analysis() -> SpiceExportOptions {
    SpiceExportOptions {
        transient: false,
        ..Default::default()
    }
}

fn snapshot(editor: &Editor) -> serde_json::Value {
    serde_json::to_value(editor.snapshot()).unwrap()
}

fn prepare(editor: &mut Editor, options: SpiceExportOptions) -> PreparedSpiceExport {
    let info = editor
        .open_spice_export_named("Divider.tsm".into(), true)
        .unwrap();
    editor
        .prepare_spice_export(&info.session, options, Path::new("User Examples"))
        .unwrap()
}

#[test]
fn unknown_pin_geometry_cannot_truncate_an_existing_export_file() {
    let mut editor = editor();
    let id = editor.sheet.place("R", Point::new(44, 20));
    editor.sheet.set_value(id, "1k");
    let prepared = prepare(&mut editor, no_analysis());
    let file = TestFile::new("cir");
    std::fs::write(&file.0, "existing exported circuit").unwrap();
    let before = snapshot(&editor);
    let error = editor
        .export_spice(&prepared, Some(&file.0), &mut Progress::default())
        .unwrap_err();
    assert!(error.contains("terminal mapping"), "{error}");
    assert_eq!(
        std::fs::read_to_string(&file.0).unwrap(),
        "existing exported circuit"
    );
    assert_eq!(snapshot(&editor), before);
}

#[test]
fn reference_choices_defaults_masks_and_native_file_suggestions_are_preserved() {
    let mut editor = editor();
    let info = editor
        .open_spice_export_named("Divider.tsm".into(), true)
        .unwrap();
    assert_eq!(info.options.selection().mask(), 1);
    assert_eq!(info.options.target, SpiceTarget::Tina);
    assert_eq!(info.options.macro_mode, MacroMode::Reference);
    assert_eq!(
        info.targets
            .iter()
            .map(|choice| choice.target)
            .collect::<Vec<_>>(),
        SpiceTarget::ALL
    );
    assert!(info.targets[0].reason.is_none());
    assert!(info.targets[1].reason.is_none());
    assert!(info.targets[2].reason.is_none());
    assert!(info.targets[3].reason.is_none());
    assert!(info.targets[4].reason.is_none());
    assert!(info.targets[5].reason.is_none());
    let fallback = Path::new("User Examples");
    for mask in 0..8 {
        let options = SpiceExportOptions {
            transient: mask & 1 != 0,
            dc_transfer: mask & 4 != 0,
            ac_transfer: mask & 2 != 0,
            ..Default::default()
        };
        assert_eq!(options.selection().mask(), mask);
        let encoded = serde_json::to_value(options).unwrap();
        assert_eq!(
            serde_json::from_value::<SpiceExportOptions>(encoded.clone()).unwrap(),
            options
        );
        let mut untrusted = encoded;
        untrusted["sourceFile"] = "arbitrary.tsm".into();
        assert!(serde_json::from_value::<SpiceExportOptions>(untrusted).is_err());
    }
    let prepared = editor
        .prepare_spice_export(&info.session, info.options, fallback)
        .unwrap();
    assert_eq!(prepared.suggested_name, "Divider.tina.cir");
    assert_eq!(prepared.initial_directory, fallback);
    let source = TestFile::new("tsm");
    editor.save(&source.0).unwrap();
    let info = editor.open_spice_export().unwrap();
    let prepared = editor
        .prepare_spice_export(&info.session, no_analysis(), fallback)
        .unwrap();
    assert_eq!(prepared.initial_directory, source.0.parent().unwrap());
    assert_eq!(
        prepared.suggested_name,
        format!(
            "{}.tina.cir",
            source.0.file_stem().unwrap().to_str().unwrap()
        )
    );
}

#[test]
fn target_visibility_is_captured_per_dialog_and_hidden_requests_do_not_supersede_valid_exports() {
    let mut editor = editor();
    let standard = editor.open_spice_export().unwrap();
    assert_eq!(
        standard
            .targets
            .iter()
            .map(|choice| choice.target)
            .collect::<Vec<_>>(),
        [SpiceTarget::Tina, SpiceTarget::PSpice]
    );
    assert!(standard.targets[1].reason.is_none());
    let current = editor
        .prepare_spice_export(&standard.session, no_analysis(), Path::new(""))
        .unwrap();
    for target in SpiceTarget::ALL.into_iter().skip(2) {
        assert!(
            editor
                .prepare_spice_export(
                    &standard.session,
                    SpiceExportOptions {
                        target,
                        ..no_analysis()
                    },
                    Path::new("")
                )
                .unwrap_err()
                .contains("not offered")
        );
    }
    let output = TestFile::new("cir");
    editor
        .export_spice(&current, Some(&output.0), &mut Progress::default())
        .unwrap();
    let extended = editor.open_spice_export_with_targets(true).unwrap();
    assert_eq!(
        extended
            .targets
            .iter()
            .map(|choice| choice.target)
            .collect::<Vec<_>>(),
        SpiceTarget::ALL
    );
    let prepared = editor
        .prepare_spice_export(
            &extended.session,
            SpiceExportOptions {
                target: SpiceTarget::LtSpice,
                ..no_analysis()
            },
            Path::new(""),
        )
        .unwrap();
    let newer = editor.open_spice_export_with_targets(false).unwrap();
    assert_eq!(newer.targets.len(), 2);
    let before = std::fs::read(&output.0).unwrap();
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut Progress::default())
            .is_err()
    );
    assert_eq!(std::fs::read(&output.0).unwrap(), before);
}

#[test]
fn workspace_captures_the_persisted_target_setting_without_changing_the_document() {
    let file = TestFile::new("json");
    std::fs::write(&file.0, r#"{"extended_spice_export":true}"#).unwrap();
    let preferences = crate::EditorPreferences::read(&file.0);
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let before = serde_json::to_value(workspace.snapshot()).unwrap();
    let extended = workspace
        .open_spice_export_with_targets(preferences.extended_spice_export())
        .unwrap();
    assert_eq!(extended.targets.len(), 6);
    assert!(extended.targets[2].reason.is_none());
    assert!(extended.targets[3].reason.is_none());
    assert!(extended.targets[4].reason.is_none());
    assert!(extended.targets[5].reason.is_none());
    assert_eq!(serde_json::to_value(workspace.snapshot()).unwrap(), before);
    let standard = workspace.open_spice_export_with_targets(false).unwrap();
    assert_eq!(standard.targets.len(), 2);
}

#[test]
fn pspice_output_maps_retained_descending_dc_and_zero_initialization_without_editor_changes() {
    let output = TestFile::new("cir");
    let mut editor = editor();
    let mut dc = DcTransferSettings::default();
    dc.main.input = "V1".into();
    dc.main.start = "10".into();
    dc.main.end = "0".into();
    dc.main.points = "3".into();
    editor
        .prepare_analysis(AnalysisRequest::DcTransfer { settings: dc })
        .unwrap();
    editor
        .prepare_analysis(AnalysisRequest::Transient {
            settings: TransientSettings {
                starting_point:
                    tiara_simulation::analysis_request::StartingPoint::ZeroInitialValues,
                ..Default::default()
            },
        })
        .unwrap();
    let info = editor
        .open_spice_export_named("Divider.tsm".into(), false)
        .unwrap();
    let before = snapshot(&editor);
    let retained = serde_json::to_value(editor.analysis_status()).unwrap();
    let prepared = editor
        .prepare_spice_export(
            &info.session,
            SpiceExportOptions {
                target: SpiceTarget::PSpice,
                dc_transfer: true,
                ac_transfer: true,
                ..Default::default()
            },
            Path::new("User Examples"),
        )
        .unwrap();
    assert_eq!(prepared.suggested_name, "Divider.pspice.cir");
    let mut progress = Progress::default();
    editor
        .export_spice(&prepared, Some(&output.0), &mut progress)
        .unwrap();
    let text = std::fs::read_to_string(&output.0).unwrap();
    assert!(text.starts_with("Divider (PSpice format)\n"));
    assert!(text.contains("\n.DC LIN V1 1e1 0e0 5e0\n"));
    assert!(text.contains("SKIPBP\n"));
    assert!(!text.contains("UIC"));
    assert!(text.contains(" AC 1e1\n"));
    assert!(text.ends_with("\n.LIB\n\n.END\n"));
    assert_eq!(progress.0, ["Exporting...", "closed"]);
    assert_eq!(snapshot(&editor), before);
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        retained
    );
}

#[test]
fn changed_analysis_groups_drive_defaults_without_changing_results_or_repeat() {
    let mut editor = editor();
    assert_eq!(
        editor
            .open_spice_export()
            .unwrap()
            .options
            .selection()
            .mask(),
        1
    );
    let mut settings = DcTransferSettings::default();
    settings.main.input = "V1".into();
    editor
        .prepare_analysis(AnalysisRequest::DcTransfer { settings })
        .unwrap();
    assert_eq!(
        editor
            .open_spice_export()
            .unwrap()
            .options
            .selection()
            .mask(),
        4
    );
    editor
        .prepare_analysis(AnalysisRequest::OperatingPoint)
        .unwrap();
    let before = serde_json::to_value(editor.analysis_status()).unwrap();
    assert_eq!(
        editor
            .open_spice_export()
            .unwrap()
            .options
            .selection()
            .mask(),
        4
    );
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        before
    );
    let mut ac = AcTransferSettings {
        diagrams: vec![tiara_simulation::analysis_request::AcDiagram::Phase],
        ..AcTransferSettings::default()
    };
    editor
        .prepare_analysis(AnalysisRequest::AcTransfer {
            settings: ac.clone(),
        })
        .unwrap();
    assert_eq!(
        editor
            .open_spice_export()
            .unwrap()
            .options
            .selection()
            .mask(),
        4
    );
    ac.start_frequency = "20".into();
    editor
        .prepare_analysis(AnalysisRequest::AcTransfer { settings: ac })
        .unwrap();
    assert_eq!(
        editor
            .open_spice_export()
            .unwrap()
            .options
            .selection()
            .mask(),
        6
    );
    editor
        .prepare_analysis(AnalysisRequest::Transient {
            settings: TransientSettings {
                end_display: "2u".into(),
                ..Default::default()
            },
        })
        .unwrap();
    assert_eq!(
        editor
            .open_spice_export()
            .unwrap()
            .options
            .selection()
            .mask(),
        7
    );
}

#[test]
fn numeric_equivalents_and_independent_tabs_keep_the_correct_preselection() {
    let mut workspace = Workspace::default();
    let first = workspace.new_document(true);
    workspace
        .active_mut()
        .prepare_analysis(AnalysisRequest::Transient {
            settings: TransientSettings {
                start_display: "-0".into(),
                end_display: "0.000001".into(),
                ..Default::default()
            },
        })
        .unwrap();
    workspace
        .active_mut()
        .prepare_analysis(AnalysisRequest::AcTransfer {
            settings: AcTransferSettings {
                start_frequency: "20".into(),
                points: "fallback".into(),
                ..Default::default()
            },
        })
        .unwrap();
    assert_eq!(
        workspace
            .open_spice_export()
            .unwrap()
            .options
            .selection()
            .mask(),
        2
    );
    workspace.new_document(true);
    assert_eq!(
        workspace
            .open_spice_export()
            .unwrap()
            .options
            .selection()
            .mask(),
        1
    );
    workspace.activate(&first.document_id).unwrap();
    assert_eq!(
        workspace
            .open_spice_export()
            .unwrap()
            .options
            .selection()
            .mask(),
        2
    );
    let source = TestFile::new("tsm");
    workspace.active_mut().save(&source.0).unwrap();
    workspace.active_mut().open(&source.0).unwrap();
    assert_eq!(
        workspace
            .open_spice_export()
            .unwrap()
            .options
            .selection()
            .mask(),
        1
    );
}

#[test]
fn real_output_uses_retained_settings_and_preserves_editor_results_history_and_save_state() {
    let output = TestFile::new("cir");
    let mut editor = editor();
    let operating_point = editor
        .prepare_analysis(AnalysisRequest::OperatingPoint)
        .unwrap();
    let run = operating_point.execute().unwrap();
    editor.finish_analysis(&operating_point, run).unwrap();
    let mut dc = DcTransferSettings::default();
    dc.main.input = "V1".into();
    dc.main.end = "10".into();
    dc.main.points = "3".into();
    editor
        .prepare_analysis(AnalysisRequest::DcTransfer { settings: dc })
        .unwrap();
    editor
        .prepare_analysis(AnalysisRequest::Transient {
            settings: TransientSettings {
                end_display: "2u".into(),
                ..Default::default()
            },
        })
        .unwrap();
    editor
        .prepare_analysis(AnalysisRequest::AcTransfer {
            settings: AcTransferSettings {
                start_frequency: "1k".into(),
                end_frequency: "2k".into(),
                ..Default::default()
            },
        })
        .unwrap();
    let before = snapshot(&editor);
    let retained = serde_json::to_value(editor.analysis_status()).unwrap();
    let options = SpiceExportOptions {
        dc_transfer: true,
        ac_transfer: true,
        ..Default::default()
    };
    let prepared = prepare(&mut editor, options);
    let mut progress = Progress::default();
    assert_eq!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut progress)
            .unwrap(),
        Some(output.0.clone())
    );
    let text = std::fs::read_to_string(&output.0).unwrap();
    assert!(text.starts_with("Divider (TINA Netlist Editor format)\n"));
    assert!(text.contains("\n.DC LIN V1 0 10 5\n"));
    assert!(text.contains("\n.AC DEC 100 1000 2000\n"));
    let transient: Vec<_> = text
        .lines()
        .find(|line| line.starts_with(".TRAN "))
        .unwrap()
        .split_whitespace()
        .collect();
    assert!((transient[1].parse::<f64>().unwrap() - 2e-6 / 1000.0).abs() < 1e-20);
    assert!((transient[2].parse::<f64>().unwrap() - 2e-6).abs() < 1e-18);
    assert!(text.contains(" AC 10\n"));
    assert!(text.ends_with("\n.END\n"));
    assert_eq!(snapshot(&editor), before);
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        retained
    );
    assert_eq!(progress.0, ["Exporting...", "closed"]);
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut progress)
            .is_err()
    );
    let repeat = editor
        .prepare_spice_export(
            &prepared.session,
            SpiceExportOptions {
                macro_mode: MacroMode::Content,
                ..options
            },
            Path::new("User Examples"),
        )
        .unwrap();
    assert!(
        editor
            .export_spice(&repeat, Some(&output.0), &mut progress)
            .unwrap()
            .is_some()
    );
    assert_eq!(std::fs::read_to_string(&output.0).unwrap(), text);
}

#[test]
fn picker_cancellation_precedes_invalid_analysis_and_unsupported_component_conversion() {
    let mut editor = editor();
    editor
        .sheet
        .place_pinned("Unsupported model", Point::new(100, 100), Vec::new());
    let before = snapshot(&editor);
    let prepared = prepare(
        &mut editor,
        SpiceExportOptions {
            dc_transfer: true,
            ..Default::default()
        },
    );
    let mut progress = Progress::default();
    assert_eq!(
        editor.export_spice(&prepared, None, &mut progress).unwrap(),
        None
    );
    assert!(progress.0.is_empty());
    assert_eq!(snapshot(&editor), before);
    assert!(editor.spice_export.as_ref().unwrap().pending.is_none());
    let output = TestFile::new("cir");
    std::fs::write(&output.0, "keep").unwrap();
    let prepared = editor
        .prepare_spice_export(&prepared.session, no_analysis(), Path::new(""))
        .unwrap();
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut progress)
            .unwrap_err()
            .contains("Unsupported model")
    );
    assert!(progress.0.is_empty());
    assert_eq!(std::fs::read_to_string(&output.0).unwrap(), "keep");
}

#[test]
fn superseded_picker_requests_and_late_cancel_cannot_modify_the_current_operation() {
    let mut editor = editor();
    let older = prepare(&mut editor, SpiceExportOptions::default());
    let current = editor
        .prepare_spice_export(&older.session, no_analysis(), Path::new(""))
        .unwrap();
    let output = TestFile::new("cir");
    std::fs::write(&output.0, "keep").unwrap();
    let mut progress = Progress::default();
    assert!(
        editor
            .export_spice(&older, Some(&output.0), &mut progress)
            .unwrap_err()
            .contains("request changed")
    );
    editor.export_spice(&older, None, &mut progress).unwrap();
    assert_eq!(
        editor.spice_export.as_ref().unwrap().pending.as_deref(),
        Some(current.operation.as_str())
    );
    editor
        .export_spice(&current, Some(&output.0), &mut progress)
        .unwrap();
    let newest = prepare(&mut editor, no_analysis());
    editor.close_spice_export(&older.session);
    editor
        .export_spice(&newest, Some(&output.0), &mut progress)
        .unwrap();
    editor.close_spice_export(&newest.session);
    assert!(
        editor
            .prepare_spice_export(&newest.session, no_analysis(), Path::new(""))
            .is_err()
    );
}

#[test]
fn changed_source_scope_path_and_selected_settings_refuse_output_but_selection_does_not() {
    let output = TestFile::new("cir");
    std::fs::write(&output.0, "keep").unwrap();
    let mut editor = editor();
    let prepared = prepare(&mut editor, SpiceExportOptions::default());
    let resistor = editor
        .snapshot()
        .parts
        .iter()
        .find(|part| part.kind == "R")
        .unwrap()
        .id
        .number();
    editor
        .edit(Edit::Value {
            id: resistor,
            value: "4k".into(),
        })
        .unwrap();
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut Progress::default())
            .is_err()
    );
    assert_eq!(std::fs::read_to_string(&output.0).unwrap(), "keep");
    let prepared = prepare(&mut editor, SpiceExportOptions::default());
    editor
        .prepare_analysis(AnalysisRequest::Transient {
            settings: TransientSettings {
                end_display: "5u".into(),
                ..Default::default()
            },
        })
        .unwrap();
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut Progress::default())
            .unwrap_err()
            .contains("Selected analysis settings changed")
    );
    let prepared = prepare(&mut editor, SpiceExportOptions::default());
    editor
        .prepare_analysis(AnalysisRequest::AcTransfer {
            settings: AcTransferSettings {
                points: "2".into(),
                ..Default::default()
            },
        })
        .unwrap();
    editor.edit(Edit::SelectAll {}).unwrap();
    editor
        .export_spice(&prepared, Some(&output.0), &mut Progress::default())
        .unwrap();
    let source = TestFile::new("tsm");
    let prepared = prepare(&mut editor, no_analysis());
    editor.save(&source.0).unwrap();
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut Progress::default())
            .unwrap_err()
            .contains("source file changed")
    );
    let prepared = prepare(&mut editor, no_analysis());
    editor.sheet.clear_selection();
    editor
        .sheet
        .select(editor.sheet.document().parts()[0].id, false);
    editor.enter_macro_scope().unwrap();
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut Progress::default())
            .unwrap_err()
            .contains("scope or source file changed")
    );
}

#[test]
fn tab_ownership_and_hard_link_aliases_protect_every_open_circuit() {
    let mut workspace = Workspace::default();
    let first = workspace.new_document(true);
    let first_file = TestFile::new("tsm");
    workspace.active_mut().save(&first_file.0).unwrap();
    let info = workspace.open_spice_export().unwrap();
    let prepared = workspace
        .active_mut()
        .prepare_spice_export(&info.session, no_analysis(), Path::new(""))
        .unwrap();
    let second = workspace.new_document(true);
    let second_file = TestFile::new("tsm");
    workspace.active_mut().save(&second_file.0).unwrap();
    let output = TestFile::new("cir");
    std::fs::write(&output.0, "keep").unwrap();
    assert!(
        workspace
            .export_spice(&prepared, Some(&output.0), &mut Progress::default())
            .is_err()
    );
    workspace.activate(&first.document_id).unwrap();
    let before = std::fs::read(&second_file.0).unwrap();
    assert!(
        workspace
            .export_spice(&prepared, Some(&second_file.0), &mut Progress::default())
            .unwrap_err()
            .contains("open circuit")
    );
    let alias = TestFile::new("cir");
    std::fs::hard_link(&second_file.0, &alias.0).unwrap();
    assert!(
        workspace
            .export_spice(&prepared, Some(&alias.0), &mut Progress::default())
            .unwrap_err()
            .contains("open circuit")
    );
    assert_eq!(std::fs::read(&second_file.0).unwrap(), before);
    assert_eq!(std::fs::read(&alias.0).unwrap(), before);
    let own_alias = TestFile::new("cir");
    std::fs::hard_link(&first_file.0, &own_alias.0).unwrap();
    assert!(
        workspace
            .active_mut()
            .export_spice(&prepared, Some(&own_alias.0), &mut Progress::default())
            .unwrap_err()
            .contains("open circuit")
    );
    workspace
        .export_spice(&prepared, Some(&output.0), &mut Progress::default())
        .unwrap();
    workspace.activate(&second.document_id).unwrap();
    workspace.close_spice_export(&info.session);
}

#[test]
fn unsupported_analyses_wrong_extensions_and_io_errors_preserve_existing_output_and_close_progress()
{
    let mut editor = editor();
    let output = TestFile::new("cir");
    std::fs::write(&output.0, "keep").unwrap();
    let prepared = prepare(
        &mut editor,
        SpiceExportOptions {
            target: SpiceTarget::Simplis,
            ac_transfer: true,
            ..no_analysis()
        },
    );
    let mut progress = Progress::default();
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut progress)
            .unwrap_err()
            .contains("SIMPLIS")
    );
    assert_eq!(progress.0, ["Exporting...", "closed"]);
    assert_eq!(std::fs::read_to_string(&output.0).unwrap(), "keep");
    let prepared = prepare(&mut editor, no_analysis());
    let wrong = TestFile::new("tsc");
    std::fs::write(&wrong.0, "keep native").unwrap();
    assert!(
        editor
            .export_spice(&prepared, Some(&wrong.0), &mut progress)
            .unwrap_err()
            .contains(".cir")
    );
    assert_eq!(std::fs::read_to_string(&wrong.0).unwrap(), "keep native");
    let failed = output
        .0
        .with_extension("missing-directory")
        .join("failed.cir");
    assert!(
        editor
            .export_spice(&prepared, Some(&failed), &mut progress)
            .unwrap_err()
            .contains("file write failed")
    );
    assert_eq!(
        progress.0,
        ["Exporting...", "closed", "Exporting...", "closed"]
    );
    assert!(!failed.exists());
    assert_eq!(std::fs::read_to_string(&output.0).unwrap(), "keep");
}

#[test]
fn failed_file_open_keeps_the_session_but_successful_open_and_new_invalidate_it() {
    let mut editor = editor();
    let source = TestFile::new("tsm");
    editor.save(&source.0).unwrap();
    let output = TestFile::new("cir");
    let prepared = prepare(&mut editor, no_analysis());
    assert!(
        editor
            .open(&source.0.with_extension("missing.tsm"))
            .is_err()
    );
    editor
        .export_spice(&prepared, Some(&output.0), &mut Progress::default())
        .unwrap();
    let prepared = prepare(&mut editor, no_analysis());
    editor.open(&source.0).unwrap();
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut Progress::default())
            .is_err()
    );
    let prepared = prepare(&mut editor, no_analysis());
    editor.new_document();
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut Progress::default())
            .is_err()
    );
    assert!(editor.open_spice_export().is_err());
}

#[test]
fn native_macro_scope_and_parameterized_sources_are_refused_without_output() {
    let mut editor = editor();
    let output = TestFile::new("cir");
    let part = editor.sheet.document().parts()[0].id;
    editor.sheet.select(part, false);
    editor.enter_macro_scope().unwrap();
    let info = editor.open_spice_export().unwrap();
    assert!(info.blocked.unwrap().contains("Macro scope"));
    let prepared = editor
        .prepare_spice_export(&info.session, no_analysis(), Path::new(""))
        .unwrap();
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut Progress::default())
            .unwrap_err()
            .contains("Macro scope")
    );
    editor.leave_macro_scope().unwrap();
    editor.macro_metadata.parameters = "Gain=2".into();
    let info = editor.open_spice_export().unwrap();
    assert!(info.blocked.unwrap().contains("Parameterized macro"));
    let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("analog/rlc.tsc");
    editor.open(&source).unwrap();
    let info = editor.open_spice_export().unwrap();
    assert!(info.blocked.unwrap().contains("Native circuit"));
    let prepared = editor
        .prepare_spice_export(&info.session, no_analysis(), Path::new(""))
        .unwrap();
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut Progress::default())
            .unwrap_err()
            .contains("Native circuit")
    );
    assert!(!output.0.exists());
}

#[test]
fn ltspice_target_writes_retained_descending_dc_without_changing_editor_state() {
    let mut editor = editor();
    let mut settings = DcTransferSettings::default();
    settings.main.input = "V1".into();
    settings.main.start = "10".into();
    settings.main.end = "0".into();
    settings.main.points = "3".into();
    editor
        .prepare_analysis(AnalysisRequest::DcTransfer { settings })
        .unwrap();
    let info = editor
        .open_spice_export_named("Divider.tsm".into(), true)
        .unwrap();
    assert!(
        info.targets
            .iter()
            .find(|choice| choice.target == SpiceTarget::LtSpice)
            .unwrap()
            .reason
            .is_none()
    );
    let prepared = editor
        .prepare_spice_export(
            &info.session,
            SpiceExportOptions {
                target: SpiceTarget::LtSpice,
                dc_transfer: true,
                ..no_analysis()
            },
            Path::new("User Examples"),
        )
        .unwrap();
    assert_eq!(prepared.suggested_name, "Divider.ltspice.cir");
    let before = snapshot(&editor);
    let retained = serde_json::to_value(editor.analysis_status()).unwrap();
    let output = TestFile::new("cir");
    let mut progress = Progress::default();
    editor
        .export_spice(&prepared, Some(&output.0), &mut progress)
        .unwrap();
    let text = std::fs::read_to_string(&output.0).unwrap();
    assert!(text.starts_with("Divider (LTSpice format)\n"));
    assert!(text.contains("\n.DC V1 1e1 0e0 -5e0\n"));
    assert!(!text.contains(".LIB") && !text.contains(".TRAN") && !text.contains(".AC"));
    assert!(text.ends_with("\n.END\n"));
    assert_eq!(progress.0, ["Exporting...", "closed"]);
    assert_eq!(snapshot(&editor), before);
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        retained
    );
}

#[test]
fn ltspice_multiple_analysis_error_preserves_output_and_allows_a_corrected_request() {
    let mut editor = editor();
    let info = editor
        .open_spice_export_named("Divider.tsm".into(), true)
        .unwrap();
    let output = TestFile::new("cir");
    std::fs::write(&output.0, "keep this circuit").unwrap();
    let options = SpiceExportOptions {
        target: SpiceTarget::LtSpice,
        ac_transfer: true,
        ..Default::default()
    };
    let prepared = editor
        .prepare_spice_export(&info.session, options, Path::new(""))
        .unwrap();
    let before = snapshot(&editor);
    let mut progress = Progress::default();
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut progress)
            .unwrap_err()
            .contains("one selected analysis")
    );
    assert_eq!(
        std::fs::read_to_string(&output.0).unwrap(),
        "keep this circuit"
    );
    assert_eq!(snapshot(&editor), before);
    assert_eq!(progress.0, ["Exporting...", "closed"]);
    let corrected = editor
        .prepare_spice_export(
            &info.session,
            SpiceExportOptions {
                transient: false,
                ..options
            },
            Path::new(""),
        )
        .unwrap();
    editor
        .export_spice(&corrected, Some(&output.0), &mut progress)
        .unwrap();
    let text = std::fs::read_to_string(&output.0).unwrap();
    assert!(text.contains("\n.AC ") && !text.contains("\n.TRAN "));
    assert_eq!(snapshot(&editor), before);
}

#[test]
fn ltspice_cancellation_precedes_conversion_and_negative_ac_values_are_preserved() {
    let mut editor = editor();
    let voltage = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "V1")
        .unwrap()
        .id;
    editor.sheet.set_value(voltage, "-10");
    let prepared = prepare(
        &mut editor,
        SpiceExportOptions {
            target: SpiceTarget::LtSpice,
            ac_transfer: true,
            ..no_analysis()
        },
    );
    let before = snapshot(&editor);
    let output = TestFile::new("cir");
    let mut progress = Progress::default();
    assert!(
        editor
            .export_spice(&prepared, None, &mut progress)
            .unwrap()
            .is_none()
    );
    assert!(progress.0.is_empty() && !output.0.exists());
    let prepared = prepare(
        &mut editor,
        SpiceExportOptions {
            target: SpiceTarget::LtSpice,
            ac_transfer: true,
            ..no_analysis()
        },
    );
    editor
        .export_spice(&prepared, Some(&output.0), &mut progress)
        .unwrap();
    let text = std::fs::read_to_string(&output.0).unwrap();
    let source = text.lines().find(|line| line.starts_with("V1 ")).unwrap();
    assert!(source.ends_with(" -1e1 AC=-1e1"), "{source}");
    assert_eq!(snapshot(&editor), before);
}

#[test]
fn simetrix_writes_retained_analyses_and_language_before_the_device_cards() {
    let mut editor = editor();
    let mut settings = DcTransferSettings::default();
    settings.main.input = "V1".into();
    settings.main.start = "10".into();
    settings.main.end = "0".into();
    settings.main.points = "3".into();
    editor
        .prepare_analysis(AnalysisRequest::DcTransfer { settings })
        .unwrap();
    editor
        .prepare_analysis(AnalysisRequest::Transient {
            settings: TransientSettings {
                starting_point:
                    tiara_simulation::analysis_request::StartingPoint::ZeroInitialValues,
                ..Default::default()
            },
        })
        .unwrap();
    let info = editor
        .open_spice_export_named("Divider.tsm".into(), true)
        .unwrap();
    assert!(
        info.targets
            .iter()
            .find(|choice| choice.target == SpiceTarget::Simetrix)
            .unwrap()
            .reason
            .is_none()
    );
    let prepared = editor
        .prepare_spice_export(
            &info.session,
            SpiceExportOptions {
                target: SpiceTarget::Simetrix,
                dc_transfer: true,
                ac_transfer: true,
                ..Default::default()
            },
            Path::new("User Examples"),
        )
        .unwrap();
    assert_eq!(prepared.suggested_name, "Divider.simetrix.cir");
    let before = snapshot(&editor);
    let retained = serde_json::to_value(editor.analysis_status()).unwrap();
    let output = TestFile::new("cir");
    let mut progress = Progress::default();
    editor
        .export_spice(&prepared, Some(&output.0), &mut progress)
        .unwrap();
    let text = std::fs::read_to_string(&output.0).unwrap();
    assert!(text.starts_with("Divider (SIMetrix format)\n*#SIMETRIX\n"));
    assert!(text.contains("\n.DC DEVICE V1 LIST 1e1 5e0 0e0\n"));
    assert!(text.contains("\n.AC ") && text.contains("\n.TRAN ") && text.contains(" UIC\n"));
    assert!(text.contains(" AC 1e1 0\n"));
    assert!(!text.contains(".LIB") && !text.contains("SKIPBP"));
    assert!(text.ends_with("\n.END\n"));
    assert_eq!(progress.0, ["Exporting...", "closed"]);
    assert_eq!(snapshot(&editor), before);
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        retained
    );
}

#[test]
fn simetrix_cancel_and_conversion_failure_preserve_existing_output_then_a_corrected_source_exports()
{
    let mut editor = editor();
    let voltage = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "V1")
        .unwrap()
        .id;
    editor.sheet.set_value(voltage, "PULSE(0 1 0 1n 1n 1m 2m)");
    let options = SpiceExportOptions {
        target: SpiceTarget::Simetrix,
        ac_transfer: true,
        ..no_analysis()
    };
    let prepared = prepare(&mut editor, options);
    let before = snapshot(&editor);
    let output = TestFile::new("cir");
    std::fs::write(&output.0, "keep the previous netlist").unwrap();
    let mut progress = Progress::default();
    assert!(
        editor
            .export_spice(&prepared, None, &mut progress)
            .unwrap()
            .is_none()
    );
    assert!(progress.0.is_empty());
    let prepared = prepare(&mut editor, options);
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut progress)
            .unwrap_err()
            .contains("V1")
    );
    assert_eq!(
        std::fs::read_to_string(&output.0).unwrap(),
        "keep the previous netlist"
    );
    assert_eq!(snapshot(&editor), before);
    editor.sheet.set_value(voltage, "-10");
    let prepared = prepare(&mut editor, options);
    let corrected = snapshot(&editor);
    editor
        .export_spice(&prepared, Some(&output.0), &mut progress)
        .unwrap();
    let text = std::fs::read_to_string(&output.0).unwrap();
    let source = text.lines().find(|line| line.starts_with("V1 ")).unwrap();
    assert!(source.ends_with(" -1e1 AC 1e1 180"), "{source}");
    assert_eq!(snapshot(&editor), corrected);
}

#[test]
fn xyce_writes_retained_descending_dc_and_actual_circuit_output_requests() {
    let mut editor = editor();
    let mut settings = DcTransferSettings::default();
    settings.main.input = "V1".into();
    settings.main.start = "10".into();
    settings.main.end = "0".into();
    settings.main.points = "3".into();
    editor
        .prepare_analysis(AnalysisRequest::DcTransfer { settings })
        .unwrap();
    let info = editor
        .open_spice_export_named("Divider.tsm".into(), true)
        .unwrap();
    assert!(
        info.targets
            .iter()
            .find(|choice| choice.target == SpiceTarget::Xyce)
            .unwrap()
            .reason
            .is_none()
    );
    let prepared = editor
        .prepare_spice_export(
            &info.session,
            SpiceExportOptions {
                target: SpiceTarget::Xyce,
                dc_transfer: true,
                ..no_analysis()
            },
            Path::new("User Examples"),
        )
        .unwrap();
    assert_eq!(prepared.suggested_name, "Divider.xyce.cir");
    let before = snapshot(&editor);
    let retained = serde_json::to_value(editor.analysis_status()).unwrap();
    let output = TestFile::new("cir");
    let mut progress = Progress::default();
    editor
        .export_spice(&prepared, Some(&output.0), &mut progress)
        .unwrap();
    let text = std::fs::read_to_string(&output.0).unwrap();
    assert!(text.starts_with("Divider (Xyce format)\n"));
    assert!(text.contains("\n.DC V1 LIST 1e1 5e0 0e0\n"));
    let print = text
        .lines()
        .find(|line| line.starts_with(".PRINT "))
        .unwrap();
    assert!(print.starts_with(".PRINT DC FORMAT=CSV PRECISION=17 V("));
    for name in ["V1", "R1", "R2"] {
        assert!(print.contains(&format!("I({name})")));
    }
    assert!(!text.contains(".TRAN") && !text.contains(".AC") && !text.contains(".LIB"));
    assert!(text.ends_with("\n.END\n"));
    assert_eq!(progress.0, ["Exporting...", "closed"]);
    assert_eq!(snapshot(&editor), before);
    assert_eq!(
        serde_json::to_value(editor.analysis_status()).unwrap(),
        retained
    );
}

#[test]
fn xyce_multiple_analysis_failure_preserves_output_and_corrected_ac_request_keeps_source_polarity()
{
    let mut editor = editor();
    let voltage = editor
        .sheet
        .document()
        .parts()
        .iter()
        .find(|part| part.label == "V1")
        .unwrap()
        .id;
    editor.sheet.set_value(voltage, "-10");
    let info = editor
        .open_spice_export_named("Divider.tsm".into(), true)
        .unwrap();
    let options = SpiceExportOptions {
        target: SpiceTarget::Xyce,
        ac_transfer: true,
        ..Default::default()
    };
    let prepared = editor
        .prepare_spice_export(&info.session, options, Path::new(""))
        .unwrap();
    let output = TestFile::new("cir");
    std::fs::write(&output.0, "keep this output").unwrap();
    let before = snapshot(&editor);
    let mut progress = Progress::default();
    assert!(
        editor
            .export_spice(&prepared, None, &mut progress)
            .unwrap()
            .is_none()
    );
    assert!(progress.0.is_empty());
    let prepared = editor
        .prepare_spice_export(&info.session, options, Path::new(""))
        .unwrap();
    assert!(
        editor
            .export_spice(&prepared, Some(&output.0), &mut progress)
            .unwrap_err()
            .contains("one selected analysis")
    );
    assert_eq!(
        std::fs::read_to_string(&output.0).unwrap(),
        "keep this output"
    );
    assert_eq!(snapshot(&editor), before);
    let corrected = editor
        .prepare_spice_export(
            &info.session,
            SpiceExportOptions {
                transient: false,
                ..options
            },
            Path::new(""),
        )
        .unwrap();
    editor
        .export_spice(&corrected, Some(&output.0), &mut progress)
        .unwrap();
    let text = std::fs::read_to_string(&output.0).unwrap();
    assert!(text.contains("\n.AC ") && text.contains("\n.PRINT AC FORMAT=CSV PRECISION=17 "));
    assert!(!text.contains(".TRAN") && !text.contains(".OPTIONS OUTPUT"));
    let source = text.lines().find(|line| line.starts_with("V1 ")).unwrap();
    assert!(source.ends_with(" -1e1 AC 1e1 180"), "{source}");
    assert_eq!(snapshot(&editor), before);
}
