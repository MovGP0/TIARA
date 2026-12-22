use std::path::{Path, PathBuf};

use iced::widget::text_editor;
use tiara_core::analysis_result_publishing::{AnalysisPoint, AnalysisSeries, AxisLabels};
use tiara_core::netlist_editor::{
    AnalysisCommand, AnalysisCompletion, AnalysisPayload, AnalysisPublication, EditorCompileKind,
    ParameterDialogCommit, ParameterDirective, ParameterDirectiveWrite,
    SimulationParameterSnapshot, WarningVisibility,
};
use tiara_core::netlist_viewer::{
    CaretPosition, Diagnostic, GuardDecision, ReplaceMode, SavePromptChoice, SearchOptions,
    SearchOutcome, SelectionMode,
};

use super::{
    CloseDisposition, DeactivationRequest, DragOverInput, EditorCommand, EditorDragSource,
    Lifecycle, LineColors, Message, Window,
};

#[test]
fn generated_netlist_adoption_detaches_the_previous_saved_file() {
    let mut editor = Window::default();
    editor
        .document
        .load(PathBuf::from("previous.cir"), "old file".into());
    editor.show_netlist("* generated circuit\n.END\n");
    editor
        .document
        .editor
        .record_editor_text("* changed circuit\n.END\n".into());
    assert_eq!(
        editor.document.plan_save(),
        tiara_core::netlist_editor::SavePlan::SelectPath
    );
    assert_eq!(
        editor.document.recent_files,
        [PathBuf::from("previous.cir")]
    );
}

#[test]
fn generated_netlist_adoption_resets_the_saved_baseline_and_undo_history() {
    let mut editor = Window::default();
    editor.document.editor.record_editor_text("old edit".into());
    editor.document.editor.mark_saved();
    editor.show_netlist("* generated circuit\n.END\n");
    assert!(!editor.document.editor.undo());
    assert_eq!(editor.text(), "* generated circuit\n.END\n");
    assert!(!editor.document.editor.modified);
}

fn window() -> Window {
    Window::new(
        PathBuf::from("help"),
        tiara_core::analysis_options::AnalysisOptions::default(),
        crate::advanced_analysis_options::AdvancedOptions::default(),
    )
}

fn update(window: &mut Window, message: Message) {
    drop(window.update(message));
}

fn series() -> AnalysisSeries {
    AnalysisSeries::new(
        "series",
        AxisLabels::new("x", "y"),
        [AnalysisPoint::new(1.0, 2.0)],
    )
}

#[test]
fn guarded_new_resumes_after_save_as_cancel_without_testing_a_save_result() {
    let mut window = window();
    window.document.editor.record_editor_text("old".to_owned());
    update(&mut window, Message::New);
    update(&mut window, Message::UnsavedChoice(SavePromptChoice::Yes));
    assert_eq!(window.document.editor.text, "old");
    update(&mut window, Message::SavePathSelected(None));
    assert_eq!(window.document.file_name, Path::new("noname.cir"));
    assert!(window.document.editor.text.is_empty());
    assert!(!window.document.editor.modified);
}

#[test]
fn open_loads_clean_document_updates_recent_files_and_clears_messages() {
    let mut window = window();
    window.diagnostics.push(Diagnostic {
        message: "old".to_owned(),
        source_line: None,
        source_identifier: None,
    });
    update(
        &mut window,
        Message::FileLoaded(PathBuf::from("input.cir"), Ok("R1".to_owned())),
    );
    assert_eq!(window.document.editor.text, "R1");
    assert!(!window.document.editor.modified);
    assert_eq!(window.document.recent_files, [PathBuf::from("input.cir")]);
    assert!(window.diagnostics.is_empty());
}

#[test]
fn every_repository_spice_example_reaches_the_netlist_editor() {
    let examples = Path::new(env!("TIARA_EXAMPLES")).to_path_buf();
    let mut sources = walkdir::WalkDir::new(&examples)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .map(walkdir::DirEntry::into_path)
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("cir"))
        })
        .collect::<Vec<_>>();
    sources.sort();
    assert!(
        !sources.is_empty(),
        "{} has no SPICE examples",
        examples.display()
    );

    for source in sources {
        let text = tiara_core::netlist_viewer::read_netlist(&source)
            .unwrap_or_else(|error| panic!("{}: {error}", source.display()));
        assert!(
            !text.trim().is_empty(),
            "{} contains no netlist text",
            source.display()
        );

        let mut editor = window();
        update(
            &mut editor,
            Message::FileLoaded(source.clone(), Ok(text.clone())),
        );

        assert_eq!(
            editor.document.file_name,
            source,
            "{} was not assigned to the editor",
            source.display()
        );
        assert_eq!(
            editor.text(),
            text,
            "{} changed while opening",
            source.display()
        );
        assert!(
            !editor.document.editor.modified,
            "{} was marked as an unsaved edit",
            source.display()
        );
    }
}

#[test]
fn save_as_and_existing_save_keep_recovered_modified_timing() {
    let mut window = window();
    window.document.editor.record_editor_text("R1".to_owned());
    update(
        &mut window,
        Message::SavePathSelected(Some(PathBuf::from("saved.cir"))),
    );
    assert!(window.document.editor.modified);
    update(
        &mut window,
        Message::FileWritten(PathBuf::from("saved.cir"), Ok(())),
    );
    assert!(!window.document.editor.modified);
    assert_eq!(window.document.file_name, Path::new("saved.cir"));
    window.document.editor.record_editor_text("R2".to_owned());
    update(&mut window, Message::Save);
    assert!(window.document.editor.modified);
    update(
        &mut window,
        Message::FileWritten(PathBuf::from("saved.cir"), Ok(())),
    );
    assert!(!window.document.editor.modified);
}

#[test]
fn print_setup_close_and_edit_commands_are_typed_or_headless() {
    let mut window = window();
    window.document.editor.record_editor_text("a\nb".to_owned());
    update(&mut window, Message::Print);
    update(&mut window, Message::PrintDialogFinished(true));
    assert_eq!(
        window.print_request.as_ref().expect("print").lines,
        ["a", "b"]
    );
    update(&mut window, Message::PrinterSetup);
    assert!(window.printer_setup.is_some());
    update(&mut window, Message::Exit);
    assert!(window.close_request.is_some());
    update(
        &mut window,
        Message::SelectionChanged(0..1, SelectionMode::Column),
    );
    update(&mut window, Message::Cut);
    assert_eq!(window.document.editor.text, "\nb");
    update(&mut window, Message::Undo);
    assert_eq!(window.document.editor.text, "a\nb");
}

#[test]
fn paste_forwards_to_other_focus_and_local_paste_preserves_selection_mode_adapter() {
    let mut window = window();
    window.set_editor_focus(false);
    update(&mut window, Message::Paste);
    assert_eq!(window.forwarded_command, Some(0x0302));
    window.set_editor_focus(true);
    update(&mut window, Message::PasteText(Some("R1".to_owned())));
    assert_eq!(window.document.editor.text, "R1");
}

#[test]
fn unavailable_paste_is_a_noop_but_present_empty_text_replaces_the_selected_source() {
    let mut window = window();
    window
        .document
        .load("owned.cir".into(), "saved text".into());
    update(
        &mut window,
        Message::SelectionChanged(0..5, SelectionMode::Normal),
    );
    let before = window.document.clone();
    update(&mut window, Message::PasteText(None));
    assert_eq!(window.document, before);
    update(&mut window, Message::PasteText(Some(String::new())));
    assert_eq!(window.document.editor.text, " text");
    assert!(window.document.editor.modified);
    update(&mut window, Message::Undo);
    assert_eq!(window.document.editor.text, "saved text");
    assert!(!window.document.editor.modified);
}

#[test]
fn find_replace_and_repeat_keep_current_options() {
    let mut window = window();
    window
        .document
        .editor
        .record_editor_text("R1 R2 R1".to_owned());
    update(
        &mut window,
        Message::SelectionChanged(0..0, SelectionMode::Normal),
    );
    update(&mut window, Message::Find);
    update(
        &mut window,
        Message::SearchSubmitted(SearchOptions {
            query: "R1".to_owned(),
            ..SearchOptions::default()
        }),
    );
    assert_eq!(window.document.editor.selection, 0..2);
    update(&mut window, Message::SearchAgain);
    assert_eq!(window.document.editor.selection, 6..8);
    update(&mut window, Message::Replace);
    update(
        &mut window,
        Message::SearchSubmitted(SearchOptions {
            query: "R1".to_owned(),
            replacement: "X".to_owned(),
            replace_mode: ReplaceMode::All,
            ..SearchOptions::default()
        }),
    );
    assert_eq!(window.document.editor.text, "X R2 X");
}

#[test]
fn compile_and_erc_keep_context_and_location_binding() {
    let mut window = window();
    update(&mut window, Message::Compile);
    assert_eq!(
        window.compile_job.as_ref().expect("compile").request.kind,
        EditorCompileKind::Compile
    );
    update(&mut window, Message::ElectricalRulesCheck);
    assert!(
        window
            .compile_job
            .as_ref()
            .expect("erc")
            .request
            .bind_message_locations
    );
}

#[test]
fn analysis_requests_cover_host_routes_and_manager_publication() {
    let mut window = window();
    update(
        &mut window,
        Message::RunAnalysis(AnalysisCommand::AcMultisine),
    );
    let request_id = window.analysis_job.as_ref().expect("request").id;
    assert_eq!(
        window
            .analysis_job
            .as_ref()
            .expect("request")
            .request
            .setup_selector,
        Some(3)
    );
    update(
        &mut window,
        Message::AnalysisFinished {
            request_id,
            completion: AnalysisCompletion::succeeded(AnalysisPayload::None),
        },
    );
    assert!(matches!(
        window.analysis_publication,
        Some(AnalysisPublication::Host(_))
    ));

    update(
        &mut window,
        Message::RunAnalysis(AnalysisCommand::Transient),
    );
    let request_id = window.analysis_job.as_ref().expect("request").id;
    update(
        &mut window,
        Message::AnalysisFinished {
            request_id,
            completion: AnalysisCompletion::succeeded(AnalysisPayload::Series(series())),
        },
    );
    assert_eq!(
        window.analysis_publication,
        Some(AnalysisPublication::PublishedByManager)
    );
    assert_eq!(window.analysis_results.results().len(), 1);
}

#[test]
fn symbolic_cancel_and_parameter_dialog_commit_remain_staged() {
    let mut window = window();
    update(
        &mut window,
        Message::RunAnalysis(AnalysisCommand::AcSemiSymbolicResult),
    );
    let request_id = window.analysis_job.as_ref().expect("request").id;
    update(
        &mut window,
        Message::AnalysisFinished {
            request_id,
            completion: AnalysisCompletion::Cancelled,
        },
    );
    assert_eq!(window.analysis_publication, Some(AnalysisPublication::Noop));

    update(&mut window, Message::SetParameters);
    update(
        &mut window,
        Message::ParametersFinished(Some(ParameterDialogCommit {
            snapshot: SimulationParameterSnapshot::default(),
            first_changed_directive: Some(ParameterDirectiveWrite {
                directive: ParameterDirective::Tnom,
                text: ".OPTIONS TNOM=27".to_owned(),
            }),
        })),
    );
    assert_eq!(
        window
            .parameter_directive
            .as_ref()
            .expect("directive")
            .directive,
        ParameterDirective::Tnom
    );
}

#[test]
fn options_commit_cancel_warning_help_and_navigation_preserve_boundaries() {
    let mut window = window();
    update(&mut window, Message::Options);
    assert!(window.options_dialog.is_some());
    let child = window.analysis_options_window();
    update(&mut window, Message::OptionsFinished(None));
    assert!(window.committed_options.is_none());
    drop(child);

    update(&mut window, Message::ToggleWarnings);
    assert_eq!(window.warnings, WarningVisibility::Hidden);
    update(&mut window, Message::Help);
    assert_eq!(
        window.help_request.as_ref().expect("help").base_file,
        Path::new("help/TINA.CHM")
    );
    update(&mut window, Message::Compile);
    let request_id = window.compile_job.as_ref().expect("compile").id;
    update(
        &mut window,
        Message::CompilerFinished {
            request_id,
            diagnostics: vec![Diagnostic {
                message: "line".to_owned(),
                source_line: Some(14),
                source_identifier: None,
            }],
        },
    );
    update(&mut window, Message::DiagnosticSelected(Some(0)));
    update(&mut window, Message::EditSelectedSource);
    assert_eq!(window.navigation.as_ref().expect("navigation").line, 14);
    update(&mut window, Message::ClearMessages);
    assert!(window.diagnostics.is_empty());
}

#[test]
fn create_show_activate_and_deactivate_keep_host_boundaries_typed() {
    let mut window = window();
    assert_eq!(window.lifecycle(), Lifecycle::Created);
    window.form_shown(WarningVisibility::Hidden, 196, 56);
    assert_eq!(window.lifecycle(), Lifecycle::Shown);
    assert_eq!(window.memo_half_height, 98);
    window.mark_editor_context_pending();
    window.form_activated();
    let activation = window.take_activation_request().expect("activation");
    assert!(activation.publish_editor_context);
    assert!(activation.caption.contains("noname.cir"));
    assert_eq!(window.lifecycle(), Lifecycle::Active);
    window.form_activated();
    assert!(
        !window
            .take_activation_request()
            .expect("second activation")
            .publish_editor_context
    );
    window.form_deactivated();
    assert_eq!(
        window.take_deactivation_request(),
        Some(DeactivationRequest)
    );
    assert_eq!(window.lifecycle(), Lifecycle::Inactive);
}

#[test]
fn idle_availability_uses_selection_and_clipboard_and_freezes_after_close() {
    let mut window = window();
    window.document.editor.record_editor_text("R1".to_owned());
    window
        .document
        .editor
        .set_selection(0..2, SelectionMode::Normal);
    window.refresh_idle_commands(true);
    assert_eq!(
        window.command_availability().enabled,
        [
            EditorCommand::Cut,
            EditorCommand::Copy,
            EditorCommand::Paste,
            EditorCommand::Delete,
        ]
        .into_iter()
        .collect()
    );
    assert_eq!(
        window.query_close(Some(SavePromptChoice::No)),
        GuardDecision::Continue {
            request_save: false
        }
    );
    window.refresh_idle_commands(false);
    assert!(
        window
            .command_availability()
            .enabled
            .contains(&EditorCommand::Paste)
    );
}

#[test]
fn cancelled_close_resumes_idle_and_closed_form_persists_state() {
    let mut window = window();
    window.document.editor.record_editor_text("R1".to_owned());
    assert_eq!(window.query_close(None), GuardDecision::Cancel);
    window.refresh_idle_commands(true);
    assert!(
        window
            .command_availability()
            .enabled
            .contains(&EditorCommand::Paste)
    );
    window.form_closed();
    assert_eq!(
        window.take_close_disposition(),
        Some(CloseDisposition::Free)
    );
    assert!(window.take_persistence_request().is_some());
    assert_eq!(window.lifecycle(), Lifecycle::Closed);
}

#[test]
fn destroy_releases_transient_state_once() {
    let mut window = window();
    window.diagnostics.push(Diagnostic {
        message: "old".to_owned(),
        source_line: None,
        source_identifier: None,
    });
    window.form_destroyed();
    window.form_destroyed();
    assert_eq!(window.lifecycle(), Lifecycle::Destroyed);
    assert!(window.diagnostics.is_empty());
    assert!(window.take_persistence_request().is_some());
}

#[test]
fn drag_accepts_only_memo_source_and_scales_diagnostic_height() {
    let mut window = window();
    window.form_shown(WarningVisibility::Visible, 196, 56);
    let outcome = window.memo_drag_over(DragOverInput {
        source: EditorDragSource::Memo,
        current_ppi: 144,
    });
    assert!(outcome.accepted);
    assert_eq!(outcome.diagnostic_height, Some(84));
    assert_eq!(window.take_drag_outcome(), Some(outcome));
    let rejected = window.memo_drag_over(DragOverInput {
        source: EditorDragSource::Other,
        current_ppi: 96,
    });
    assert!(!rejected.accepted);
    assert!(rejected.diagnostic_height.is_none());
}

#[test]
fn diagnostic_navigation_sets_and_editor_input_clears_special_line() {
    let mut window = window();
    window.diagnostics.push(Diagnostic {
        message: "error".to_owned(),
        source_line: Some(12),
        source_identifier: None,
    });
    let mut resolver = |_: &str| None;
    assert!(window.diagnostic_double_click_with(0, &mut resolver));
    assert_eq!(
        window.special_line_colors(12),
        Some(LineColors {
            foreground: 0x00ff_ffff,
            background: 0x80,
        })
    );
    assert_eq!(window.cursor_status(), "Line:12 Col:1");
    window.memo_key_down();
    assert!(window.special_line_colors(12).is_none());
    window.highlighted_line = Some(12);
    window.memo_mouse_down();
    assert!(window.highlighted_line.is_none());
}

#[test]
fn diagnostic_resolver_and_text_prefix_cover_both_recovered_routes() {
    let mut window = window();
    window.diagnostics.extend([
        Diagnostic {
            message: "included source".to_owned(),
            source_line: None,
            source_identifier: Some("amp.lib".to_owned()),
        },
        Diagnostic {
            message: "[27] malformed value".to_owned(),
            source_line: None,
            source_identifier: None,
        },
    ]);
    let mut resolver = |source: &str| (source == "amp.lib").then_some(19);
    assert!(window.diagnostic_double_click_with(0, &mut resolver));
    assert_eq!(window.take_navigation().expect("source line").line, 19);
    assert!(window.diagnostic_double_click_with(1, &mut resolver));
    assert_eq!(window.take_navigation().expect("prefix line").line, 27);
}

#[test]
fn key_up_synchronizes_text_and_cursor_status() {
    let mut window = window();
    window.editor = text_editor::Content::with_text("R1 1 0 1k");
    window.highlighted_line = Some(3);
    window.memo_key_up(CaretPosition { line: 3, column: 5 });
    assert_eq!(window.document.editor.text, "R1 1 0 1k\n");
    assert_eq!(window.cursor_status(), "Line:3 Col:5");
    assert!(window.highlighted_line.is_none());
}

#[test]
fn dialog_find_and_replace_report_outcomes_and_keep_options() {
    let mut window = window();
    window
        .document
        .editor
        .record_editor_text("R1 r1".to_owned());
    window
        .document
        .editor
        .set_selection(0..0, SelectionMode::Normal);
    let find = SearchOptions {
        query: "R1".to_owned(),
        case_sensitive: true,
        ..SearchOptions::default()
    };
    assert_eq!(window.find_from_dialog(&find), SearchOutcome::Found);
    let replace = SearchOptions {
        query: "R1".to_owned(),
        replacement: "X".to_owned(),
        replace_mode: ReplaceMode::All,
        ..SearchOptions::default()
    };
    assert_eq!(
        window.replace_from_dialog(&replace),
        SearchOutcome::Replaced(2)
    );
    assert_eq!(window.document.editor.text, "X X");
}

#[test]
fn update_routes_all_editor_message_variants() {
    let mut window = window();
    update(
        &mut window,
        Message::EditorAction(text_editor::Action::Edit(text_editor::Edit::Paste(
            "R1".to_owned().into(),
        ))),
    );
    assert!(window.document.editor.text.contains("R1"));

    update(
        &mut window,
        Message::SelectionChanged(0..2, SelectionMode::Normal),
    );
    update(&mut window, Message::Copy);
    update(&mut window, Message::Delete);
    assert!(!window.document.editor.text.contains("R1"));

    update(&mut window, Message::Undo);
    assert!(window.document.editor.text.contains("R1"));

    update(&mut window, Message::SelectAll);
    update(&mut window, Message::Cut);
    assert!(window.document.editor.text.trim().is_empty());

    update(&mut window, Message::Paste);
    update(&mut window, Message::PasteText(None));
}

#[test]
fn update_routes_all_lifecycle_message_variants() {
    let mut window = window();
    window.document.editor.record_editor_text("R1".to_owned());
    window
        .document
        .editor
        .set_selection(0..2, SelectionMode::Normal);

    update(
        &mut window,
        Message::Idle {
            paste_available: true,
        },
    );
    assert!(
        window
            .command_availability()
            .enabled
            .contains(&EditorCommand::Paste)
    );

    update(
        &mut window,
        Message::Shown {
            warning_visibility: WarningVisibility::Hidden,
            memo_height: 196,
            diagnostic_height: 56,
        },
    );
    assert_eq!(window.lifecycle(), Lifecycle::Shown);

    window.mark_editor_context_pending();
    update(&mut window, Message::Activated);
    assert_eq!(window.lifecycle(), Lifecycle::Active);
    update(&mut window, Message::Deactivated);
    assert_eq!(window.lifecycle(), Lifecycle::Inactive);

    update(&mut window, Message::CloseQuery(Some(SavePromptChoice::No)));
    update(&mut window, Message::MemoKeyDown);
    update(
        &mut window,
        Message::MemoKeyUp(CaretPosition { line: 2, column: 3 }),
    );
    assert_eq!(window.cursor_status(), "Line:2 Col:3");
    update(&mut window, Message::MemoMouseDown);

    update(
        &mut window,
        Message::DragOver(DragOverInput {
            source: EditorDragSource::Memo,
            current_ppi: 144,
        }),
    );
    assert!(window.take_drag_outcome().is_some());

    window.diagnostics.push(Diagnostic {
        message: "[7] error".to_owned(),
        source_line: None,
        source_identifier: None,
    });
    update(&mut window, Message::DiagnosticDoubleClicked(0));
    assert_eq!(window.take_navigation().expect("navigation").line, 7);

    update(&mut window, Message::Closed);
    assert_eq!(window.lifecycle(), Lifecycle::Closed);
    update(&mut window, Message::Destroyed);
    assert_eq!(window.lifecycle(), Lifecycle::Destroyed);
}

#[test]
fn view_builds_for_default_and_diagnostic_states() {
    let mut window = window();
    drop(window.view());

    window.diagnostics.push(Diagnostic {
        message: "error".to_owned(),
        source_line: Some(2),
        source_identifier: None,
    });
    window.error = Some("failed".to_owned());
    drop(window.view());
}
