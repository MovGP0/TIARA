use std::path::{Path, PathBuf};

use crate::analysis_result_publishing::{AnalysisPoint, AnalysisSeries, AxisLabels};
use crate::netlist_viewer::{Diagnostic, SelectionMode};

use super::{
    AnalysisCommand, AnalysisCompletion, AnalysisContextMode, AnalysisPayload, AnalysisPublication,
    AnalysisRequest, AnalysisResultManager, AnalysisResultRoute, EditorCompileKind,
    NetlistEditorDocument, ParameterDialogCommit, ParameterDirective, ParameterDirectiveWrite,
    SavePlan, SimulationParameterSnapshot, SymbolicFamily, SymbolicMode, WarningVisibility,
    compile_request, complete_analysis, diagnostic_navigation, help_request, print_job,
};

fn series() -> AnalysisSeries {
    AnalysisSeries::new(
        "series",
        AxisLabels::new("x", "y"),
        [AnalysisPoint::new(1.0, 2.0)],
    )
}

#[test]
fn generated_netlist_adoption_resets_file_history_and_baseline_but_keeps_recent_files() {
    let mut document = NetlistEditorDocument::default();
    document.load(PathBuf::from("previous.cir"), "previous source".into());
    document.editor.record_editor_text("saved edit".into());
    document.editor.mark_saved();
    document.editor.select_all();
    let generation = document.circuit_generation;
    let resets = document.reset_generation;
    assert!(document.show_netlist("* generated Ω\n.END\n"));
    assert_eq!(document.file_name, Path::new("noname.cir"));
    assert_eq!(document.recent_files, [PathBuf::from("previous.cir")]);
    assert_eq!(document.circuit_generation, generation + 1);
    assert_eq!(document.reset_generation, resets + 1);
    assert_eq!(document.editor.selection, 0..0);
    assert_eq!(document.editor.text, "* generated Ω\n.END\n");
    assert!(!document.editor.undo());
    assert!(!document.editor.modified);
    assert_eq!(document.plan_save(), SavePlan::Noop);
    document
        .editor
        .record_editor_text("changed generated source".into());
    assert_eq!(document.plan_save(), SavePlan::SelectPath);
    assert!(document.editor.undo());
    assert_eq!(document.editor.text, "* generated Ω\n.END\n");
    assert!(!document.editor.modified);
}

#[test]
fn generated_netlist_adoption_preserves_every_field_of_an_unsaved_draft() {
    let mut document = NetlistEditorDocument::default();
    document.load(PathBuf::from("draft.cir"), "original".into());
    document.editor.record_editor_text("typed draft".into());
    document.editor.set_selection(1..4, SelectionMode::Column);
    let before = document.clone();
    assert!(!document.show_netlist("replacement source"));
    assert_eq!(document, before);
}

#[test]
fn new_and_open_reset_state_and_open_updates_recent_files() {
    let mut document = NetlistEditorDocument::default();
    document.editor.record_editor_text("old".to_owned());
    document.create_new();
    assert_eq!(document.file_name, Path::new("noname.cir"));
    assert!(!document.editor.modified);
    assert!(document.editor.text.is_empty());

    for index in 0..7 {
        let path = PathBuf::from(format!("{index}.cir"));
        document.load(path, format!("R{index}"));
    }
    assert_eq!(document.recent_files.len(), 5);
    assert_eq!(document.recent_files[0], Path::new("6.cir"));
    assert!(!document.editor.modified);
}

#[test]
fn save_uses_save_as_for_default_name_and_clears_before_existing_write() {
    let mut document = NetlistEditorDocument::default();
    document.editor.record_editor_text("R1".to_owned());
    assert_eq!(document.plan_save(), SavePlan::SelectPath);

    let request = document.plan_save_as(PathBuf::from("saved.cir"));
    assert_eq!(request.path, Path::new("saved.cir"));
    assert!(document.editor.modified);
    document.complete_save(&request);
    assert!(!document.editor.modified);
    document.editor.record_editor_text("R2".to_owned());
    let request = document.begin_existing_save().expect("write request");
    assert_eq!(request.text, "R2");
    assert!(document.editor.modified);
    document.complete_save(&request);
    assert!(!document.editor.modified);
}

#[test]
fn print_and_compile_requests_preserve_lines_and_erc_binding() {
    let mut document = NetlistEditorDocument {
        file_name: PathBuf::from("design.cir"),
        ..NetlistEditorDocument::default()
    };
    document.editor.record_editor_text("a\nb".to_owned());
    assert_eq!(print_job(&document).lines, ["a", "b"]);
    let erc = compile_request(&document, EditorCompileKind::ElectricalRulesCheck);
    assert!(erc.bind_message_locations);
    assert_eq!(erc.compile_mode, 0);
}

#[test]
fn analysis_plans_keep_recovered_modes_selectors_and_compile_step() {
    let multisine = AnalysisRequest::new(AnalysisCommand::AcMultisine, "source".to_owned());
    assert_eq!(multisine.context_mode, AnalysisContextMode::Mode2);
    assert_eq!(multisine.setup_selector, Some(3));
    assert_eq!(multisine.result_route, AnalysisResultRoute::AcResults);

    let fourier = AnalysisRequest::new(AnalysisCommand::FourierSeries, String::new());
    assert_eq!(fourier.context_mode, AnalysisContextMode::Mode0);
    assert_eq!(fourier.compile_mode, Some(6));
    assert_eq!(
        fourier.result_route,
        AnalysisResultRoute::FourierSeriesDialog
    );

    let digital = AnalysisRequest::new(AnalysisCommand::DigitalTransient, String::new());
    assert_eq!(digital.context_mode, AnalysisContextMode::Mode0);
    assert_eq!(digital.setup_selector, Some(0));

    let poles = AnalysisRequest::new(AnalysisCommand::PolesAndZeros, String::new());
    assert_eq!(poles.context_mode, AnalysisContextMode::Mode0);
    assert_eq!(poles.result_route, AnalysisResultRoute::PolesAndZeros);
}

#[test]
fn every_analysis_command_has_its_complete_recovered_plan() {
    use AnalysisCommand::{
        AcMultisine, AcNodalVoltages, AcSemiSymbolicResult, AcSemiSymbolicTransfer,
        AcSymbolicResult, AcTimeFunction, AcTransfer, AcTransferCharacteristic, AcVectorDiagram,
        DcNodalVoltages, DcSemiSymbolicResult, DcSymbolicResult, DcTransferCharacteristic,
        DigitalTransient, FourierSeries, FourierSpectrum, Noise, PolesAndZeros,
        SemiSymbolicTransient, SteadyState, Temperature, Transient,
    };
    use AnalysisContextMode::{Mode0, Mode2};
    use AnalysisResultRoute::{
        AcResults, AcTimeFunction as AcTimeRoute, DcTransfer, DigitalTransient as DigitalRoute,
        FourierSeriesDialog, FourierSpectrum as FourierSpectrumRoute, Noise as NoiseRoute,
        PolesAndZeros as PolesRoute, ShowResultForm, SteadyStateInternal, Symbolic,
        Temperature as TemperatureRoute, Transient as TransientRoute, VectorDiagram,
    };

    let symbolic = |family, mode| Symbolic { family, mode };
    let cases = [
        (DcNodalVoltages, Mode2, None, None, ShowResultForm),
        (DcTransferCharacteristic, Mode2, None, None, DcTransfer),
        (Temperature, Mode0, None, None, TemperatureRoute),
        (AcNodalVoltages, Mode0, None, None, ShowResultForm),
        (AcTransferCharacteristic, Mode2, None, None, AcResults),
        (AcMultisine, Mode2, None, Some(3), AcResults),
        (AcVectorDiagram, Mode0, None, None, VectorDiagram),
        (AcTimeFunction, Mode0, None, None, AcTimeRoute),
        (Transient, Mode2, None, Some(0), TransientRoute),
        (SteadyState, Mode0, None, None, SteadyStateInternal),
        (FourierSeries, Mode0, Some(6), None, FourierSeriesDialog),
        (FourierSpectrum, Mode0, None, Some(2), FourierSpectrumRoute),
        (DigitalTransient, Mode0, None, Some(0), DigitalRoute),
        (
            DcSymbolicResult,
            Mode0,
            None,
            None,
            symbolic(SymbolicFamily::DcResult, SymbolicMode::Numeric),
        ),
        (
            DcSemiSymbolicResult,
            Mode0,
            None,
            None,
            symbolic(SymbolicFamily::DcResult, SymbolicMode::SemiSymbolic),
        ),
        (
            AcSymbolicResult,
            Mode0,
            None,
            None,
            symbolic(SymbolicFamily::AcResult, SymbolicMode::Numeric),
        ),
        (
            AcSemiSymbolicResult,
            Mode0,
            None,
            None,
            symbolic(SymbolicFamily::AcResult, SymbolicMode::SemiSymbolic),
        ),
        (
            AcTransfer,
            Mode0,
            None,
            None,
            symbolic(SymbolicFamily::AcTransfer, SymbolicMode::Numeric),
        ),
        (
            AcSemiSymbolicTransfer,
            Mode0,
            None,
            None,
            symbolic(SymbolicFamily::AcTransfer, SymbolicMode::SemiSymbolic),
        ),
        (PolesAndZeros, Mode0, None, None, PolesRoute),
        (
            SemiSymbolicTransient,
            Mode0,
            None,
            None,
            symbolic(SymbolicFamily::Transient, SymbolicMode::SemiSymbolic),
        ),
        (Noise, Mode0, None, None, NoiseRoute),
    ];

    for (command, context, compile, setup, route) in cases {
        let request = AnalysisRequest::new(command, "source".to_owned());
        assert_eq!(
            (
                request.context_mode,
                request.compile_mode,
                request.setup_selector,
                request.result_route,
            ),
            (context, compile, setup, route),
            "{command:?}"
        );
    }
}

#[test]
fn transient_and_dc_transfer_compose_the_result_manager() {
    let mut manager = AnalysisResultManager::default();
    let transient = AnalysisRequest::new(AnalysisCommand::Transient, String::new());
    assert_eq!(
        complete_analysis(
            &mut manager,
            &transient,
            AnalysisCompletion::succeeded(AnalysisPayload::Series(series())),
        ),
        AnalysisPublication::PublishedByManager
    );
    let dc = AnalysisRequest::new(AnalysisCommand::DcTransferCharacteristic, String::new());
    assert_eq!(
        complete_analysis(
            &mut manager,
            &dc,
            AnalysisCompletion::succeeded(AnalysisPayload::Series(series())),
        ),
        AnalysisPublication::PublishedByManager
    );
    assert_eq!(manager.results().len(), 2);
}

#[test]
fn failed_and_cancelled_analyses_publish_nothing() {
    let request = AnalysisRequest::new(AnalysisCommand::Noise, String::new());
    let mut manager = AnalysisResultManager::default();
    assert_eq!(
        complete_analysis(&mut manager, &request, AnalysisCompletion::SetupFailed),
        AnalysisPublication::Noop
    );
    assert_eq!(
        complete_analysis(&mut manager, &request, AnalysisCompletion::Cancelled),
        AnalysisPublication::Noop
    );
}

#[test]
fn symbolic_selectors_remain_typed_and_require_text() {
    let request = AnalysisRequest::new(AnalysisCommand::AcSemiSymbolicResult, String::new());
    let mut manager = AnalysisResultManager::default();
    let publication = complete_analysis(
        &mut manager,
        &request,
        AnalysisCompletion::succeeded(AnalysisPayload::SymbolicText("V(out)".to_owned())),
    );
    let AnalysisPublication::Symbolic(symbolic) = publication else {
        panic!("symbolic request")
    };
    assert_eq!(symbolic.family, SymbolicFamily::AcResult);
    assert_eq!(symbolic.mode, SymbolicMode::SemiSymbolic);
}

#[test]
fn parameter_commit_carries_only_one_recovered_directive() {
    let commit = ParameterDialogCommit {
        snapshot: SimulationParameterSnapshot::default(),
        first_changed_directive: Some(ParameterDirectiveWrite {
            directive: ParameterDirective::Tnom,
            text: ".OPTIONS TNOM=27".to_owned(),
        }),
    };
    assert_eq!(
        commit.first_changed_directive.expect("directive").directive,
        ParameterDirective::Tnom
    );
}

#[test]
fn warnings_help_and_diagnostic_navigation_are_typed() {
    assert_eq!(
        WarningVisibility::Visible.toggled(),
        WarningVisibility::Hidden
    );
    assert_eq!(help_request(Path::new("help")).context_id, 0x1195);
    let diagnostic = Diagnostic {
        message: "line".to_owned(),
        source_line: Some(8),
        source_identifier: None,
    };
    assert_eq!(diagnostic_navigation(&diagnostic).expect("line").line, 8);

    let mut document = NetlistEditorDocument::default();
    document.editor.set_selection(0..0, SelectionMode::Normal);
    assert!(document.editor.copy_selection().is_none());
}

#[test]
fn compilation_uses_the_edited_snapshot_and_is_invalidated_by_changes_and_reloads() {
    let mut document = NetlistEditorDocument::default();
    let generated = "Generated\nV1 a 0 42\nR1 a 0 1k\n.end";
    let edited = "Draft\nV1 a 0 7\nR1 a 0 2k\n.op\n.end";
    document.show_netlist(generated);
    let stale = compile_request(&document, EditorCompileKind::Compile);
    document.editor.record_editor_text(edited.into());
    assert!(stale.compile(&document).is_err());
    let saved = document.clone();
    let request = compile_request(&document, EditorCompileKind::Compile);
    let program = request.compile(&document).unwrap();
    assert_eq!(program.netlist.title, "Draft");
    assert_eq!(program.netlist.lines[0], "V1 a 0 7e0");
    assert_eq!(document, saved);
    assert!(
        compile_request(&document, EditorCompileKind::ElectricalRulesCheck)
            .compile(&document)
            .is_err()
    );
    document.load(PathBuf::from("other.cir"), edited.into());
    assert!(request.compile(&document).is_err());
    document
        .editor
        .record_editor_text("Invalid\nR1 a 0 1k2k\n.end".into());
    let invalid = compile_request(&document, EditorCompileKind::Compile);
    let error = invalid.compile(&document).unwrap_err();
    assert_eq!(&invalid.source[error.bytes], "1k2k");
}
